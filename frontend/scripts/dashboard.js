// The dashboard: a gauge cluster for speed and revs, and the other readings
// as tiles grouped by what they tell the driver.

const container = document.getElementById("dashboard-cards");

const REV_LIMIT = 8000;
const REDLINE = 6500;
// Length of the gauge arc: 240 degrees of a circle of radius 90.
const ARC = 90 * ((240 * Math.PI) / 180);
const ARC_PATH = "M 32.06 165 A 90 90 0 1 1 187.94 165";

const GROUPS = [
  { id: "engine", title: "Engine", match: () => true },
  { id: "trip", title: "Trip and fuel", match: (name) => /^(Est\.|Trip)/.test(name) },
  {
    id: "history",
    title: "Since codes were cleared",
    match: (name) => /Codes Cleared|Check Engine/.test(name),
  },
];

// Bars for readings with a known range. `ok` is what a healthy, warmed-up
// engine shows. A bar is left out if the unit differs, for example °F.
const METERS = {
  "Coolant Temp.": { unit: "°C", min: 40, max: 120, ok: [75, 102] },
  "Control Module Voltage": { unit: "V", min: 10, max: 16, ok: [13, 15] },
  "Engine Load": { unit: "%", min: 0, max: 100 },
  "Throttle Pos.": { unit: "%", min: 0, max: 100 },
};

function element(tag, className, text) {
  const node = document.createElement(tag);
  if (className) node.className = className;
  if (text !== undefined) node.textContent = text;
  return node;
}

function cluster() {
  let gauge = container.querySelector(".cluster");
  if (gauge) return gauge;

  const redline = ARC * (1 - REDLINE / REV_LIMIT);
  gauge = element("div", "cluster");
  gauge.innerHTML = `
    <svg viewBox="0 0 220 190" role="img" aria-label="Speed and engine revs">
      <path class="track" d="${ARC_PATH}" />
      <path class="redline" d="${ARC_PATH}"
        stroke-dasharray="0 ${ARC - redline} ${redline}" />
      <path class="revs" d="${ARC_PATH}" stroke-dasharray="0 ${ARC * 2}" />
      <text class="speed" x="110" y="118">–</text>
      <text class="speed-unit" x="110" y="138">km/h</text>
      <text class="rpm" x="110" y="170">–</text>
      <text x="110" y="184">rpm</text>
    </svg>`;
  container.prepend(gauge);
  return gauge;
}

function updateCluster(name, unit, value) {
  const gauge = cluster();
  const known = unit.toLowerCase() !== "no data";

  if (name === "Vehicle Speed") {
    gauge.querySelector(".speed").textContent = known ? value : "–";
    if (known) {
      gauge.querySelector(".speed-unit").textContent = unit.toLowerCase().replace("kmh", "km/h");
    }
    return;
  }

  gauge.querySelector(".rpm").textContent = known ? value : "–";
  const share = known ? Math.min(value / REV_LIMIT, 1) : 0;
  gauge.querySelector(".revs").setAttribute("stroke-dasharray", `${share * ARC} ${ARC * 2}`);
  // Nothing to draw at zero; round caps would still leave a dot.
  gauge.querySelector(".revs").style.visibility = share > 0 ? "visible" : "hidden";
  gauge.classList.toggle("high", value >= REDLINE);
}

function tiles(name) {
  // The last group that matches, so "Engine" takes whatever no other does.
  const group = [...GROUPS].reverse().find((candidate) => candidate.match(name));
  let section = container.querySelector(`[data-group="${group.id}"]`);

  if (!section) {
    section = element("section", "reading-group");
    section.dataset.group = group.id;
    section.append(element("h2", "", group.title), element("div", "reading-tiles"));
    // Keep the groups in their listed order, whichever reading came first.
    const later = GROUPS.slice(GROUPS.indexOf(group) + 1)
      .map((next) => container.querySelector(`[data-group="${next.id}"]`))
      .find(Boolean);
    container.insertBefore(section, later ?? null);
  }

  return section.querySelector(".reading-tiles");
}

function createCard(name) {
  const card = element("div", "card");
  const value = element("div", "value");
  value.append(document.createTextNode(""), element("span", "unit"));
  card.append(element("h3", "", name), value);
  tiles(name).append(card);
  return card;
}

function updateMeter(card, name, unit, value) {
  const range = METERS[name];
  let meter = card.querySelector(".meter");

  if (!range || range.unit !== unit) {
    meter?.remove();
    return;
  }

  if (!meter) {
    meter = element("div", "meter");
    meter.append(element("span"));
    card.append(meter);
  }

  const share = (value - range.min) / (range.max - range.min);
  meter.firstChild.style.width = `${Math.max(0, Math.min(share, 1)) * 100}%`;
  if (range.ok) {
    meter.dataset.state = value >= range.ok[0] && value <= range.ok[1] ? "ok" : "warn";
  }
}

export function updateReading({ name, unit, value }) {
  if (name === "Vehicle Speed" || name === "Engine Speed") {
    updateCluster(name, unit, value);
    return;
  }

  const card =
    [...container.querySelectorAll(".card")].find(
      (candidate) => candidate.querySelector("h3")?.textContent === name,
    ) ?? createCard(name);
  if (card.classList.contains("dimmed")) return;

  // Readings the car does not give are hidden until it does.
  const missing = unit.toLowerCase() === "no data";
  card.classList.toggle("no-data", missing);

  const valueElement = card.querySelector(".value");
  valueElement.firstChild.textContent = missing ? "N/A " : `${value} `;
  valueElement.querySelector(".unit").textContent = missing ? "" : unit;
  updateMeter(card, name, unit, value);
}
