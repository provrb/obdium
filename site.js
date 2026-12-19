// Shared by every page: top bar, page list, outline, footer, search and
// the Markdown reader. README.md explains how to add a page.

const REPO = "https://github.com/provrb/obdium";
const REPO_API = REPO.replace("github.com", "api.github.com/repos");
const BRANCH = "gh-pages";

// Page views are counted by GoatCounter (goatcounter.com). Put the site
// code here: "obdium" for obdium.goatcounter.com. Empty turns counting off.
const GOATCOUNTER = "provrb";
const IS_LOCAL = ["localhost", "127.0.0.1", "[::1]", ""].includes(location.hostname);

const WORDS_A_MINUTE = 200;
const COPIED_MS = 1500;
// Section tabs shown in the top bar before the rest go under "More".
const MAX_TABS = 4;

// Pages in reading order. `path` is from the site root; `icon` is a key
// of APP_ICONS. `startClosed` keeps a section folded in the page list until
// it is opened or one of its pages is visited.
const SECTIONS = [
  {
    title: "Before You Start",
    icon: "before",
    pages: [
      { title: "What OBDium Can and Can't Do", path: "before_you_start/capabilities.html" },
      { title: "Supported Adapters", path: "before_you_start/supported_adapters.html" },
      { title: "Tested Vehicles", path: "before_you_start/tested_vehicles.html" },
      { title: "System Requirements", path: "before_you_start/system_requirements.html" },
    ],
  },
  {
    title: "Installing",
    icon: "install",
    pages: [
      { title: "Installing on Windows", path: "installing/windows.html" },
      { title: "Installing on macOS", path: "installing/macos.html" },
      { title: "Installing on Linux", path: "installing/linux.html" },
      { title: "Building from Source", path: "installing/building.html" },
    ],
  },
  {
    title: "Connecting",
    icon: "connect",
    pages: [
      { title: "Connecting Your Adapter", path: "connecting/adapter.html" },
      { title: "Choosing a Port by Hand", path: "connecting/choosing_port.html" },
      { title: "Demo Mode", path: "connecting/demo_mode.html" },
    ],
  },
  {
    title: "Troubleshooting",
    icon: "help",
    pages: [
      { title: "Adapter or Port Not Listed", path: "troubleshooting/no_port.html" },
      { title: "Connected but No Data", path: "troubleshooting/no_data.html" },
      { title: "App Won't Open or Is Blank", path: "troubleshooting/wont_open.html" },
    ],
  },
  {
    title: "Live Data",
    icon: "gauge",
    pages: [
      { title: "The Dashboard", path: "live_data/dashboard.html" },
      { title: "Live Graphs", path: "live_data/graphs.html" },
      { title: "Supported PIDs", path: "live_data/pids.html" },
    ],
  },
  {
    title: "Trouble Codes",
    icon: "codes",
    pages: [
      { title: "Scanning for Trouble Codes", path: "trouble_codes/scanning.html" },
      { title: "Understanding a Trouble Code", path: "trouble_codes/understanding.html" },
      { title: "Freeze Frame Data", path: "trouble_codes/freeze_frame.html" },
      { title: "Explaining a Code with AI", path: "trouble_codes/explain.html" },
      { title: "Clearing Trouble Codes", path: "trouble_codes/clearing.html" },
      { title: "I/M Readiness Tests", path: "trouble_codes/readiness.html" },
    ],
  },
  {
    title: "VIN Decoding",
    icon: "vin",
    pages: [
      { title: "Decoding a VIN", path: "vin_decoding/decoding.html" },
      { title: "Manufacturer-Specific Information", path: "vin_decoding/manu_specific.html" },
    ],
  },
  {
    title: "Agent Access (MCP)",
    icon: "agent",
    pages: [
      { title: "What Agent Access Is", path: "agent/what_is.html" },
      { title: "Connecting an AI Agent", path: "agent/connecting.html" },
      { title: "What an Agent Can Do", path: "agent/permissions.html" },
    ],
  },
  {
    title: "Reference",
    icon: "reference",
    pages: [
      { title: "OBD Protocols Explained", path: "reference/obd_protocols.html" },
      { title: "Units and Refresh Rates", path: "reference/units.html" },
      { title: "The Terminal", path: "reference/terminal.html" },
      { title: "Preferences", path: "reference/preferences.html" },
    ],
  },
  {
    // The next generation of the app. The sections above are for 1.x.
    title: "OBDium Alterra",
    icon: "alterra",
    startClosed: true,
    pages: [
      { title: "What Alterra Is", path: "alterra/what_is.html" },
      { title: "Installing Alterra", path: "alterra/installing.html" },
      { title: "Finding Your Way Around", path: "alterra/getting_around.html" },
      { title: "Connecting in Alterra", path: "alterra/connecting.html" },
      { title: "Spaces", path: "alterra/spaces.html" },
      { title: "Editing a Space", path: "alterra/editing_spaces.html" },
      { title: "Sharing and Deleting Spaces", path: "alterra/sharing_spaces.html" },
      { title: "Live Data and Graphs", path: "alterra/live_data.html" },
      { title: "Looking Back and Markers", path: "alterra/history.html" },
      { title: "Recordings", path: "alterra/recordings.html" },
      { title: "Alerts", path: "alterra/alerts.html" },
      { title: "Maker Readings", path: "alterra/maker_readings.html" },
      { title: "Trouble Codes in Alterra", path: "alterra/trouble_codes.html" },
      { title: "Readiness and Test Results", path: "alterra/readiness.html" },
      { title: "My Cars and VIN Decoding", path: "alterra/cars.html" },
      { title: "PIDs and the Terminal", path: "alterra/pids_terminal.html" },
      { title: "Agent Access in Alterra", path: "alterra/agent.html" },
      { title: "Alterra Preferences", path: "alterra/preferences.html" },
    ],
  },
];

// The line above the top bar on every page. Changing `id` shows it again to
// people who closed it. Set BANNER to null to take it off the site.
const BANNER = {
  id: "alterra-preview",
  text: "OBDium Alterra, the next generation of OBDium, is ready to test.",
  shortText: "Alterra is ready to test.",
  link: "Try Alterra",
  path: "alterra/what_is.html",
};

// Derived from this file's address so links work from any folder.
const ROOT = new URL(".", document.currentScript.src);
const HOME = new URL("index.html", ROOT).href;
const APP_ICON_URL = new URL("assets/icon.png", ROOT).href;

const PAGES = SECTIONS.flatMap((section) =>
  section.pages.map((page) => ({
    ...page,
    section: section.title,
    url: new URL(page.path, ROOT).href,
  })),
);

const HERE = new URL(location.pathname.replace(/\/$/, "/index.html"), location.origin).href;
const currentIndex = PAGES.findIndex((page) => page.url === HERE);
const currentPage = PAGES[currentIndex];

const article = document.getElementById("article");
const nav = document.getElementById("nav");
const outline = document.getElementById("outline");

let articleSource = "";
let articleChanged = null;

/* ---------- Icons ---------- */

function lineIcon(shapes, { size = 16, width = 2, cls = "" } = {}) {
  return `<svg${cls && ` class="${cls}"`} xmlns="http://www.w3.org/2000/svg" width="${size}" height="${size}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="${width}" stroke-linecap="round" stroke-linejoin="round">${shapes}</svg>`;
}

const SEARCH_ICON = lineIcon(`<circle cx="11" cy="11" r="7" /><path d="m20 20-3.5-3.5" />`, { width: 2.4 });
const MENU_ICON = lineIcon(`<path d="M4 7h16M4 12h16M4 17h16" />`, { size: 20 });
const CHEVRON_ICON = lineIcon(`<path d="m9 6 6 6-6 6" />`, { size: 14, width: 2.4, cls: "chevron" });
const COPY_ICON = lineIcon(
  `<rect width="13" height="13" x="9" y="9" rx="2" /><path d="M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1" />`,
  { size: 14 },
);
const EDIT_ICON = lineIcon(
  `<path d="M12 20h9" /><path d="M16.5 3.5a2.1 2.1 0 0 1 3 3L7 19l-4 1 1-4Z" />`,
  { size: 14 },
);
const CLOSE_ICON = lineIcon(`<path d="M18 6 6 18M6 6l12 12" />`);
const CHECK_ICON = lineIcon(`<path d="M20 6 9 17l-5-5" />`, { size: 14, width: 2.4 });
const GITHUB_ICON = `<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="currentColor"><path d="M8 0C3.58 0 0 3.58 0 8c0 3.54 2.29 6.53 5.47 7.59.4.07.55-.17.55-.38 0-.19-.01-.82-.01-1.49-2.01.37-2.53-.49-2.69-.94-.09-.23-.48-.94-.82-1.13-.28-.15-.68-.52-.01-.53.63-.01 1.08.58 1.23.82.72 1.21 1.87.87 2.33.66.07-.52.28-.87.51-1.07-1.78-.2-3.64-.89-3.64-3.95 0-.87.31-1.59.82-2.15-.08-.2-.36-1.02.08-2.12 0 0 .67-.21 2.2.82.64-.18 1.32-.27 2-.27.68 0 1.36.09 2 .27 1.53-1.04 2.2-.82 2.2-.82.44 1.1.16 1.92.08 2.12.51.56.82 1.27.82 2.15 0 3.07-1.87 3.75-3.65 3.95.29.25.54.73.54 1.48 0 1.07-.01 1.93-.01 2.2 0 .21.15.46.55.38A8.013 8.013 0 0016 8c0-4.42-3.58-8-8-8z" /></svg>`;

// The app's sidebar icons (frontend/index.html on main).
const APP_ICONS = {
  before: `<rect width="8" height="4" x="8" y="2" rx="1" /><path d="M16 4h2a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2h2" /><path d="m9 14 2 2 4-4" />`,
  connect: `<circle cx="10" cy="7" r="1" /><circle cx="4" cy="20" r="1" /><path d="M4.7 19.3 19 5" /><path d="m21 3-3 1 2 2Z" /><path d="M9.26 7.68 5 12l2 5" /><path d="m10 14 5 2 3.5-3.5" /><path d="m18 12 1-1 1 1-1 1Z" />`,
  vin: `<path d="M12 20h-1a2 2 0 0 1-2-2 2 2 0 0 1-2 2H6" /><path d="M13 8h7a2 2 0 0 1 2 2v4a2 2 0 0 1-2 2h-7" /><path d="M5 16H4a2 2 0 0 1-2-2v-4a2 2 0 0 1 2-2h1" /><path d="M6 4h1a2 2 0 0 1 2 2 2 2 0 0 1 2-2h1" /><path d="M9 6v12" />`,
  gauge: `<path d="m12 14 4-4" /><path d="M3.34 19a10 10 0 1 1 17.32 0" />`,
  codes: `<path d="m21.73 18-8-14a2 2 0 0 0-3.48 0l-8 14A2 2 0 0 0 4 21h16a2 2 0 0 0 1.73-3" /><path d="M12 9v4" /><path d="M12 17h.01" />`,
  agent: `<path d="M12 8V4H8" /><rect width="16" height="12" x="4" y="8" rx="2" /><path d="M2 14h2" /><path d="M20 14h2" /><path d="M15 13v2" /><path d="M9 13v2" />`,
  install: `<path d="M12 3v12" /><path d="m7 10 5 5 5-5" /><path d="M5 21h14" />`,
  help: `<circle cx="12" cy="12" r="10" /><circle cx="12" cy="12" r="4" /><path d="m4.93 4.93 4.24 4.24" /><path d="m14.83 9.17 4.24-4.24" /><path d="m14.83 14.83 4.24 4.24" /><path d="m9.17 14.83-4.24 4.24" />`,
  alterra: `<rect width="7" height="7" x="3" y="3" rx="1" /><rect width="7" height="7" x="14" y="3" rx="1" /><rect width="7" height="7" x="14" y="14" rx="1" /><rect width="7" height="7" x="3" y="14" rx="1" />`,
  reference: `<path d="M4 19.5v-15A2.5 2.5 0 0 1 6.5 2H20v20H6.5a2.5 2.5 0 0 1 0-5H20" />`,
};

function appIcon(name) {
  return lineIcon(APP_ICONS[name], { size: 18, width: 1.9, cls: "app-icon" });
}

/* ---------- Small helpers ---------- */

function escapeHtml(text) {
  return text.replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]);
}

function slug(text) {
  return text
    .trim()
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-|-$/g, "");
}

function sourceOf(path) {
  return path.replace(/\.html$/, ".md");
}

// GitHub's editor for a page's Markdown. Without write access it offers a fork and a pull request.
function editUrl(page) {
  return `${REPO}/edit/${BRANCH}/${sourceOf(page?.path ?? "index.html")}`;
}

function pagesIn(section) {
  return PAGES.filter((page) => page.section === section.title);
}

function pageTitled(title) {
  return PAGES.find((page) => page.title === title);
}

function shortDate(date) {
  return new Date(date).toLocaleDateString("en", { year: "numeric", month: "short", day: "numeric" });
}

async function copy(text, button, done) {
  await navigator.clipboard.writeText(text);
  const before = button.innerHTML;
  button.innerHTML = done;
  setTimeout(() => (button.innerHTML = before), COPIED_MS);
}

/* ---------- Markdown ---------- */

// Supported Markdown is listed in README.md.
const HEADING = /^(#{1,4})\s+(.*)$/;
const RULE = /^---+\s*$/;
const LIST_ITEM = /^([-*]|\d+\.)\s+(.*)$/;
const TABLE_RULE = /^\|[\s:|-]+\|?\s*$/;
// Lines opening with these tags pass through as HTML until a blank line.
const HTML_BLOCK = /^<(div|ul|ol|table|details|figure|img|video|!--)/;

function renderInline(text) {
  // Finished HTML is swapped for a token so later rules leave it alone.
  const kept = [];
  const keep = (html) => `\u0000${kept.push(html) - 1}\u0000`;

  return text
    .replace(/`([^`]+)`/g, (_, code) => keep(`<code>${escapeHtml(code)}</code>`))
    .replace(/<\/?[a-zA-Z][^>]*>/g, keep)
    .replace(/!\[([^\]]*)\]\(([^)\s]+)\)/g, (_, alt, src) => keep(`<img src="${src}" alt="${escapeHtml(alt)}" />`))
    .replace(/\[([^\]]+)\]\(([^)\s]+)\)/g, (_, label, href) => `${keep(`<a href="${href}">`)}${label}${keep("</a>")}`)
    .replace(/\*\*(.+?)\*\*/g, "<strong>$1</strong>")
    .replace(/(^|[^*\w])\*([^*\s][^*]*?)\*(?!\w)/g, "$1<em>$2</em>")
    .replace(/(^|[^\w])_([^_\s][^_]*?)_(?!\w)/g, "$1<em>$2</em>")
    .replace(/\u0000(\d+)\u0000/g, (_, index) => kept[index]);
}

function renderList(lines) {
  const tag = /^\d/.test(lines[0]) ? "ol" : "ul";
  const items = [];
  for (const line of lines) {
    const item = line.match(LIST_ITEM);
    if (item) items.push({ text: item[2], under: [] });
    else items.at(-1).under.push(line);
  }

  const html = items.map((item) => {
    const indent = Math.min(...item.under.map((line) => line.search(/\S/)));
    const under = item.under.map((line) => line.slice(indent));
    const nestedAt = under.findIndex((line) => LIST_ITEM.test(line));
    const more = nestedAt < 0 ? under : under.slice(0, nestedAt);
    const nested = nestedAt < 0 ? "" : renderList(under.slice(nestedAt));
    return `<li>${renderInline([item.text, ...more].join(" "))}${nested}</li>`;
  });
  return `<${tag}>${html.join("")}</${tag}>`;
}

function renderTable([head, , ...body]) {
  const row = (line, tag) => {
    const cells = line
      .trim()
      .replace(/^\||\|$/g, "")
      .split("|")
      .map((cell) => `<${tag}>${renderInline(cell.trim())}</${tag}>`);
    return `<tr>${cells.join("")}</tr>`;
  };
  return `<table>
    <thead>${row(head, "th")}</thead>
    <tbody>${body.map((line) => row(line, "td")).join("")}</tbody>
  </table>`;
}

function renderNote(lines) {
  const warning = lines[0].trim() === "[!WARNING]";
  const text = warning ? lines.slice(1) : lines;
  return `<div class="note${warning ? " warning" : ""}">${renderInline(text.join(" "))}</div>`;
}

function renderMarkdown(source) {
  const lines = source.replace(/\r\n?/g, "\n").split("\n");
  const html = [];
  let at = 0;
  let underTitle = false;

  const take = (belongs) => {
    const taken = [];
    while (at < lines.length && belongs(lines[at])) taken.push(lines[at++]);
    return taken;
  };
  const isBlank = (line) => line.trim() === "";
  const startsBlock = (line) =>
    /^(```|>|\|)/.test(line) || [HEADING, RULE, LIST_ITEM, HTML_BLOCK].some((kind) => kind.test(line));

  while (at < lines.length) {
    const line = lines[at];
    const heading = line.match(HEADING);

    if (isBlank(line)) {
      at++;
      continue;
    }

    if (heading) {
      at++;
      const level = heading[1].length;
      html.push(`<h${level}>${renderInline(heading[2])}</h${level}>`);
      underTitle = level === 1;
      continue;
    }

    if (line.startsWith("```")) {
      at++;
      const code = take((l) => !l.startsWith("```"));
      at++;
      html.push(`<pre><code>${escapeHtml(code.join("\n"))}</code></pre>`);
    } else if (RULE.test(line)) {
      at++;
      html.push("<hr />");
    } else if (line.startsWith("|") && TABLE_RULE.test(lines[at + 1] ?? "")) {
      html.push(renderTable(take((l) => l.startsWith("|"))));
    } else if (line.startsWith(">")) {
      html.push(renderNote(take((l) => l.startsWith(">")).map((l) => l.replace(/^>\s?/, ""))));
    } else if (LIST_ITEM.test(line)) {
      html.push(renderList(take((l) => LIST_ITEM.test(l) || /^\s+\S/.test(l))));
    } else if (HTML_BLOCK.test(line)) {
      html.push(take((l) => !isBlank(l)).join("\n"));
    } else {
      const text = [lines[at++], ...take((l) => !isBlank(l) && !startsBlock(l))];
      html.push(`<p${underTitle ? ` class="lead"` : ""}>${renderInline(text.join(" "))}</p>`);
    }
    underTitle = false;
  }
  return html.join("\n");
}

async function loadArticle() {
  // 404.html holds its own HTML.
  if (article.children.length > 0) return;

  try {
    const response = await fetch(sourceOf(HERE));
    if (!response.ok) throw new Error(`The server answered ${response.status}`);
    articleSource = await response.text();
    articleChanged = response.headers.get("Last-Modified");
  } catch {
    article.innerHTML = `<h1>${escapeHtml(currentPage?.title ?? "OBDium User Manual")}</h1>
      <div class="note" data-unwritten><strong>This page could not be loaded</strong>
      Check your connection and reload. If it keeps happening, <a href="${REPO}/issues">tell us on GitHub</a>.</div>`;
    return;
  }
  article.innerHTML = renderMarkdown(articleSource);

  // Links between pages are written as .md so they also work on GitHub.
  for (const link of article.querySelectorAll("a[href]")) {
    const href = link.getAttribute("href");
    if (!/^[a-z]+:/i.test(href)) link.setAttribute("href", href.replace(/\.md(#|$)/, ".html$1"));
  }

  // A title with nothing under it is an unwritten page.
  if (article.children.length === 1) {
    article.insertAdjacentHTML(
      "beforeend",
      `<div class="note" data-unwritten><strong>This page has not been written yet</strong>
       You can <a href="${editUrl(currentPage)}">write it on GitHub</a>, in Markdown.
       If you need help with this now, <a href="${REPO}/issues">ask</a>.</div>`,
    );
  }

  const title = article.querySelector("h1")?.textContent;
  if (title && currentPage) document.title = `${title} - OBDium User Manual`;
}

/* ---------- Banner ---------- */

const BANNER_CLOSED = "obdium-banner-closed";

// Added only if it was not closed before, so it never appears and then goes.
// The "has-banner" class makes room for it (--banner-height in docs.css).
function buildBanner() {
  if (!BANNER) return;
  try {
    if (localStorage.getItem(BANNER_CLOSED) === BANNER.id) return;
  } catch {
    // Storage is blocked: it shows on every page.
  }

  document.documentElement.classList.add("has-banner");
  document.body.insertAdjacentHTML(
    "afterbegin",
    `<aside class="banner" id="banner" aria-label="Announcement">
       <p>
         <span class="long">${escapeHtml(BANNER.text)}</span>
         <span class="short">${escapeHtml(BANNER.shortText)}</span>
         <a href="${new URL(BANNER.path, ROOT).href}">${escapeHtml(BANNER.link)}</a>
       </p>
       <button id="banner-close" aria-label="Close this announcement" title="Close">${CLOSE_ICON}</button>
     </aside>`,
  );

  document.getElementById("banner-close").addEventListener("click", () => {
    try {
      localStorage.setItem(BANNER_CLOSED, BANNER.id);
    } catch {
      // It stays closed until the next page.
    }
    document.getElementById("banner").remove();
    document.documentElement.classList.remove("has-banner");
    // The button had the focus; keyboard users carry on from the top bar.
    document.querySelector("#bar .brand").focus({ preventScroll: true });
  });
}

/* ---------- Top bar ---------- */

function buildBar() {
  const tabs = SECTIONS.map((section) => {
    const current = currentPage?.section === section.title ? ` aria-current="true"` : "";
    return `<a href="${pagesIn(section)[0].url}"${current}>${escapeHtml(section.title)}</a>`;
  }).join("");

  document.getElementById("bar").innerHTML = `
    <button class="icon-button" id="menu-button" aria-label="Show all pages">${MENU_ICON}</button>
    <a class="brand" href="${HOME}">
      <img src="${APP_ICON_URL}" alt="" />
      <span>OBDium</span>
      <span class="slash">/</span>
      <span class="where">User Manual</span>
    </a>
    <nav class="bar-nav" id="bar-nav" aria-label="Sections">
      ${tabs}
      <details class="more" id="more-tabs" hidden>
        <summary>More${CHEVRON_ICON}</summary>
        <div class="menu"></div>
      </details>
    </nav>
    <button class="search-open" data-open-search>
      ${SEARCH_ICON}<span>Search the manual</span><kbd>Ctrl K</kbd>
    </button>
    <div class="bar-links">
      <button class="icon-button" data-open-search aria-label="Search the manual">${SEARCH_ICON}</button>
      <a class="button primary" href="${REPO}/releases/latest">Download<span class="version" id="bar-release" hidden></span></a>
      <a class="button" href="${REPO}">${GITHUB_ICON}GitHub repo</a>
    </div>`;

  document.getElementById("menu-button").addEventListener("click", () => {
    document.body.classList.toggle("menu-open");
  });

  const more = document.getElementById("more-tabs");
  new ResizeObserver(fitTabs).observe(document.getElementById("bar-nav"));
  document.addEventListener("click", (event) => {
    if (!more.contains(event.target)) more.open = false;
  });
}

// Shows up to MAX_TABS section tabs, fewer if they do not fit; the rest
// go under "More".
function fitTabs() {
  const tabNav = document.getElementById("bar-nav");
  const more = document.getElementById("more-tabs");
  const tabs = [...tabNav.querySelectorAll(":scope > a")];
  const overflows = () => tabNav.scrollWidth > tabNav.clientWidth;

  tabs.forEach((tab, index) => (tab.hidden = index >= MAX_TABS));
  more.hidden = tabs.length <= MAX_TABS;
  if (more.hidden && !overflows()) return;

  more.hidden = false;
  for (const tab of tabs.slice(0, MAX_TABS).reverse()) {
    if (!overflows()) break;
    tab.hidden = true;
  }

  const moved = tabs.filter((tab) => tab.hidden);
  more.querySelector(".menu").innerHTML = moved.map((tab) => tab.outerHTML.replace(" hidden", "")).join("");
  more.toggleAttribute("data-current", moved.some((tab) => tab.hasAttribute("aria-current")));
}

/* ---------- Page list ---------- */

// Open sections and scroll position are kept for the visit.
const NAV_STATE = "obdium-nav";

function buildNav() {
  const state = JSON.parse(sessionStorage.getItem(NAV_STATE)) ?? {};

  const closed = state.closed ?? SECTIONS.filter((section) => section.startClosed).map((section) => section.title);

  const sections = SECTIONS.map((section) => {
    const links = pagesIn(section)
      .map((page) => {
        const current = page === currentPage ? ` aria-current="page"` : "";
        return `<a href="${page.url}"${current}>${escapeHtml(page.title)}</a>`;
      })
      .join("");
    const open = !closed.includes(section.title) || currentPage?.section === section.title;
    return `<details data-section="${escapeHtml(section.title)}"${open ? " open" : ""}>
      <summary><span class="name">${appIcon(section.icon)}${escapeHtml(section.title)}</span>${CHEVRON_ICON}</summary>
      ${links}
    </details>`;
  }).join("");

  // showPlace fills this line in once the page's text has loaded.
  nav.innerHTML = `<a class="place" id="place" href="${HOME}#all-pages">&nbsp;</a>${sections}`;
  nav.scrollTop = state.scroll ?? 0;
  nav.querySelector("[aria-current]")?.scrollIntoView({ block: "nearest" });

  window.addEventListener("pagehide", () => {
    const closed = [...nav.querySelectorAll("details:not([open])")].map((section) => section.dataset.section);
    sessionStorage.setItem(NAV_STATE, JSON.stringify({ closed, scroll: nav.scrollTop }));
  });
}

function showPlace() {
  const facts = [];
  if (!article.querySelector("[data-unwritten]")) {
    const words = article.textContent.trim().split(/\s+/).length;
    facts.push(`${Math.max(1, Math.round(words / WORDS_A_MINUTE))} min read`);
  }
  facts.push(currentPage ? `Page ${currentIndex + 1} of ${PAGES.length}` : `${PAGES.length} pages`);
  document.getElementById("place").textContent = facts.join(" · ");
}

/* ---------- Footer ---------- */

function buildFooter() {
  const sections = SECTIONS.map(
    (section) => `<a href="${pagesIn(section)[0].url}">${escapeHtml(section.title)}</a>`,
  ).join("");

  document.body.insertAdjacentHTML(
    "beforeend",
    `<footer class="site-footer">
       <div class="columns">
         <div class="about">
           <a class="brand" href="${HOME}">
             <img src="${APP_ICON_URL}" alt="" />
             <span>OBDium</span>
           </a>
           <p>Open-source car diagnostics for ELM327 adapters.</p>
         </div>
         <div>
           <h2>Manual</h2>
           ${sections}
         </div>
         <div>
           <h2>Product</h2>
           <a href="${REPO}/releases/latest">Download</a>
           <a href="${REPO}/releases">Release notes</a>
           <a href="${pageTitled("System Requirements").url}">System requirements</a>
           <a href="${pageTitled("Supported Adapters").url}">Supported adapters</a>
         </div>
         <div>
           <h2>Project</h2>
           <a href="${REPO}">Source code</a>
           <a href="${REPO}/blob/main/CONTRIBUTING.md">Contributing</a>
           <a href="${REPO}/blob/main/LICENSE">License</a>
           <a href="https://ko-fi.com/provrb">Sponsor</a>
         </div>
         <div>
           <h2>Support</h2>
           <a href="${pageTitled("Adapter or Port Not Listed").url}">Troubleshooting</a>
           <a href="${REPO}/issues">Ask a question</a>
           <a href="${REPO}/issues/new">Report a bug</a>
         </div>
       </div>
       <p class="facts">
         <span>Free and open source under the <a href="${REPO}/blob/main/LICENSE">GPL-3.0 license</a></span>
         <a id="release" href="${REPO}/releases/latest" hidden></a>
         <a id="commit" hidden></a>
       </p>
     </footer>`,
  );

  showLatestRelease();
  showLastCommit();
}

/* ---------- Facts from GitHub ---------- */

// Cached for the visit. Returns null if GitHub does not answer.
async function github(path, pick) {
  const key = `obdium-github:${path}`;
  const saved = sessionStorage.getItem(key);
  if (saved) return JSON.parse(saved);

  try {
    const response = await fetch(REPO_API + path);
    if (!response.ok) return null;
    const data = pick(await response.json());
    sessionStorage.setItem(key, JSON.stringify(data));
    return data;
  } catch {
    return null;
  }
}

function showFact(id, text) {
  const fact = document.getElementById(id);
  fact.textContent = text;
  fact.hidden = false;
  return fact;
}

async function showLatestRelease() {
  const release = await github("/releases/latest", (r) => ({ tag: r.tag_name, date: r.published_at }));
  if (!release) return;

  showFact("release", `Latest release ${release.tag}, ${shortDate(release.date)}`);
  showFact("bar-release", release.tag);
}

async function showLastCommit() {
  const commit = await github("/commits?per_page=1", ([c]) => ({
    sha: c.sha,
    url: c.html_url,
    date: c.commit.committer.date,
  }));
  if (!commit) return;

  showFact("commit", `Last commit ${commit.sha.slice(0, 7)}, ${shortDate(commit.date)}`).href = commit.url;
}

async function showLastUpdated() {
  const path = encodeURIComponent(sourceOf(currentPage.path));
  let date = await github(`/commits?path=${path}&sha=${BRANCH}&per_page=1`, ([c]) => c?.commit.committer.date ?? null);

  // Local preview: fall back to the file's own date.
  if (!date && IS_LOCAL) date = articleChanged;
  if (date) showFact("updated", `Last updated ${shortDate(date)}`);
}

/* ---------- Page views ---------- */

// Counts this visit. GoatCounter ignores bots and counts a visitor once per
// page per session, so reloading does not add views. Previews are not counted.
function countView() {
  if (!GOATCOUNTER || IS_LOCAL) return;

  const script = document.createElement("script");
  script.async = true;
  script.src = "https://gc.zgo.at/count.js";
  script.dataset.goatcounter = `https://${GOATCOUNTER}.goatcounter.com/count`;
  document.head.append(script);
}

// Shows how many times this page has been viewed. Needs "Allow adding
// visitor counts on your website" switched on in GoatCounter's settings.
async function showViews() {
  if (!GOATCOUNTER || IS_LOCAL) return;

  try {
    const path = encodeURIComponent(location.pathname);
    const reply = await fetch(`https://${GOATCOUNTER}.goatcounter.com/counter/${path}.json`);
    if (!reply.ok) return;

    // The count arrives as text such as "1,234". Anything else is not shown.
    const { count } = await reply.json();
    if (!/^\d[\d,. ]*$/.test(count ?? "")) return;
    showFact("views", `${count} ${count === "1" ? "view" : "views"}`);
  } catch {
    // The count is optional; the page is complete without it.
  }
}

async function showContributors() {
  if (!outline) return;

  const people = await github("/contributors?per_page=100", (list) =>
    list
      .filter((person) => person.type === "User")
      .map((person) => ({ name: person.login, url: person.html_url, picture: person.avatar_url })),
  );
  if (!people?.length) return;

  const shown = people.slice(0, 14);
  const rest = people.length - shown.length;
  const faces = shown.map((person) => {
    const name = escapeHtml(person.name);
    return `<a href="${person.url}" title="${name}"><img src="${person.picture}&s=64" alt="${name}" width="32" height="32" loading="lazy" /></a>`;
  });

  outline.insertAdjacentHTML(
    "beforeend",
    `<h2>Contributors</h2>
     <p>${people.length === 1 ? "The person who has" : `The ${people.length} people who have`} written OBDium's code. It is open source, and <a href="${REPO}/blob/main/CONTRIBUTING.md">anyone can help</a>.</p>
     <div class="people">
       ${faces.join("")}
       ${rest > 0 ? `<a class="more" href="${REPO}/graphs/contributors">+${rest}</a>` : ""}
     </div>`,
  );
}

/* ---------- Around the article ---------- */

function pageActions() {
  const source = editUrl(currentPage);
  const report = `${REPO}/issues/new?title=${encodeURIComponent(`Docs: ${currentPage.title}`)}`;
  return `<a href="${source}">Edit this page on GitHub</a>
          <a href="${report}">Report a problem with this page</a>
          <a href="${REPO}/issues">Ask for help</a>`;
}

// There is no server, so feedback is sent as a prefilled GitHub issue.
function askIfHelpful() {
  const asked = document.getElementById("helpful");
  const finish = (message) => {
    asked.classList.remove("open");
    asked.innerHTML = `<span>${message}</span>`;
  };

  asked.addEventListener("click", (event) => {
    const answer = event.target.closest("[data-answer]")?.dataset.answer;
    if (!answer) return;
    const helped = answer === "yes";

    asked.classList.add("open");
    asked.innerHTML = `
      <label for="feedback">${helped ? "Good to hear. Is there anything we could add?" : "Sorry about that. What was missing or unclear?"}</label>
      <textarea id="feedback" rows="4"></textarea>
      <div class="send">
        <button class="button primary" id="send-feedback">Send feedback</button>
        <button class="button" id="cancel-feedback">Cancel</button>
        <small>Opens a GitHub issue with this filled in. You need a GitHub account to send it.</small>
      </div>`;
    const text = document.getElementById("feedback");
    text.focus();

    document.getElementById("cancel-feedback").addEventListener("click", () => finish("Thanks for the answer."));

    document.getElementById("send-feedback").addEventListener("click", () => {
      const issue = new URL(`${REPO}/issues/new`);
      issue.searchParams.set("title", `Docs feedback: ${currentPage.title}`);
      issue.searchParams.set("labels", "documentation");
      issue.searchParams.set(
        "body",
        `Page: ${currentPage.url}\nHelpful: ${helped ? "Yes" : "No"}\n\n${text.value.trim()}\n`,
      );
      window.open(issue.href, "_blank", "noopener");
      finish("Thanks. Submit the issue in the GitHub tab that opened to send it.");
    });
  });
}

function frameArticle() {
  if (!currentPage) return;

  const sectionStart = PAGES.find((page) => page.section === currentPage.section).url;
  article.insertAdjacentHTML(
    "afterbegin",
    `<div class="article-top">
       <p class="eyebrow">
         <a href="${HOME}">User Manual</a><span>/</span><a href="${sectionStart}">${escapeHtml(currentPage.section)}</a>
       </p>
       <div class="page-tools">
         <p class="eyebrow">Page controls</p>
         <div>
           <a class="page-tool" href="${editUrl(currentPage)}" title="Change this page on GitHub. It is one Markdown file">
             Edit<span class="square">${EDIT_ICON}</span>
           </a>
           <button class="page-tool" id="copy-page" title="Copy this page as Markdown, to paste into a bug report or an AI chat">
             Copy<span class="square" id="copy-page-icon">${COPY_ICON}</span>
           </button>
         </div>
       </div>
     </div>`,
  );

  document.getElementById("copy-page").addEventListener("click", () => {
    const text = `${articleSource.trim()}\n\nSource: ${currentPage.url}\n`;
    copy(text, document.getElementById("copy-page-icon"), CHECK_ICON);
  });

  const pagerLink = (page, label, cls) =>
    page ? `<a class="${cls}" href="${page.url}"><small>${label}</small>${escapeHtml(page.title)}</a>` : "";

  article.insertAdjacentHTML(
    "beforeend",
    `<div class="page-end">
       <div class="helpful" id="helpful">
         <span>Was this page helpful?</span>
         <button class="button" data-answer="yes">Yes</button>
         <button class="button" data-answer="no">No</button>
       </div>
       <p class="facts">
         <span id="views" hidden></span>
         <a id="updated" href="${REPO}/commits/${BRANCH}/${sourceOf(currentPage.path)}" hidden></a>
       </p>
     </div>
     <nav class="pager" aria-label="Previous and next page">
       ${pagerLink(PAGES[currentIndex - 1], "Previous", "previous")}
       ${pagerLink(PAGES[currentIndex + 1], "Next", "next")}
     </nav>
     <p class="page-links">${pageActions()}</p>`,
  );

  askIfHelpful();
  showLastUpdated();
  showViews();
}

function buildOutline() {
  const headings = [...article.querySelectorAll("h2, h3")].filter((heading) => !heading.closest(".topics"));
  for (const heading of headings) heading.id ||= slug(heading.textContent);

  if (outline && headings.length > 1) {
    const parts = headings
      .map((h) => `<a href="#${h.id}"${h.tagName === "H3" ? ` class="sub"` : ""}>${escapeHtml(h.textContent)}</a>`)
      .join("");
    outline.innerHTML = `<h2>On this page</h2>
      <div class="parts"><span class="marker" hidden></span>${parts}</div>`;

    const links = [...outline.querySelectorAll(".parts a")];
    const marker = outline.querySelector(".marker");
    // Just under where a heading lands when its link is clicked.
    const fold = () => parseFloat(getComputedStyle(document.documentElement).scrollPaddingTop) + 28;
    const mark = () => {
      // The last heading above the fold is current; at the bottom the last one wins.
      const atBottom = window.innerHeight + window.scrollY >= document.body.scrollHeight - 2;
      const line = fold();
      const current = atBottom
        ? headings.length - 1
        : headings.findLastIndex((heading) => heading.getBoundingClientRect().top <= line);
      links.forEach((link, index) => link.classList.toggle("current", index === current));

      marker.hidden = current < 0;
      if (current >= 0) {
        marker.style.top = `${links[current].offsetTop}px`;
        marker.style.height = `${links[current].offsetHeight}px`;
      }
    };
    window.addEventListener("scroll", mark, { passive: true });
    mark();
  }

  if (outline && currentPage) {
    outline.insertAdjacentHTML("beforeend", `<h2>This page</h2><div class="actions">${pageActions()}</div>`);
  }

  // Added last so the "#" is not in the outline's text.
  for (const heading of headings) {
    heading.insertAdjacentHTML(
      "beforeend",
      `<a class="anchor" href="#${heading.id}" aria-label="Link to this section">#</a>`,
    );
  }
}

function finishContent() {
  for (const table of article.querySelectorAll("table")) {
    const wrap = document.createElement("div");
    wrap.className = "table-scroll";
    table.replaceWith(wrap);
    wrap.append(table);
  }

  for (const pre of article.querySelectorAll("pre")) {
    const button = document.createElement("button");
    button.className = "copy";
    button.textContent = "Copy";
    button.addEventListener("click", () => copy(pre.querySelector("code").textContent, button, "Copied"));
    pre.append(button);
  }
}

function buildTopics() {
  const topics = document.getElementById("topics");
  if (!topics) return;

  topics.innerHTML = SECTIONS.map((section) => {
    const links = pagesIn(section)
      .map((page) => `<li><a href="${page.url}">${escapeHtml(page.title)}</a></li>`)
      .join("");
    return `<div><h3>${appIcon(section.icon)}${escapeHtml(section.title)}</h3><ul>${links}</ul></div>`;
  }).join("");
}

/* ---------- Search ---------- */

// No index: the first search fetches every page's Markdown and splits it
// at its headings. A result is one part.
let partsPromise = null;

function loadParts() {
  partsPromise ??= Promise.all(PAGES.map(readPage)).then((pages) => pages.flat());
  return partsPromise;
}

async function readPage(page) {
  let part = { page, heading: "", url: page.url, text: "" };
  const parts = [part];

  try {
    const response = await fetch(sourceOf(page.url));
    if (!response.ok) return parts;
    const text = document.createElement("div");
    text.innerHTML = renderMarkdown(await response.text());

    for (const cell of text.querySelectorAll("td, th, li, small")) cell.append(" ");

    for (const element of text.children) {
      if (element.matches("h1")) continue;

      if (element.matches("h2, h3")) {
        const heading = element.textContent.trim();
        part = { page, heading, url: `${page.url}#${slug(heading)}`, text: "" };
        parts.push(part);
      } else {
        part.text += element.textContent.replace(/\s+/g, " ").trim() + " ";
      }
    }
  } catch {
    // Not fetched; the page is still found by its title.
  }

  return parts;
}

function wordsOf(query) {
  return query.toLowerCase().split(/\s+/).filter(Boolean);
}

function findParts(parts, words) {
  return parts
    .map((part) => {
      const title = part.page.title.toLowerCase();
      const heading = part.heading.toLowerCase();
      const text = part.text.toLowerCase();

      // Every word must match. Heading beats title beats text.
      let score = 0;
      for (const word of words) {
        if (heading.includes(word)) score += 4;
        else if (title.includes(word)) score += part.heading ? 2 : 6;
        else if (text.includes(word)) score += 1;
        else return null;
      }
      return { part, score };
    })
    .filter(Boolean)
    .sort((a, b) => b.score - a.score)
    .slice(0, 8)
    .map((found) => found.part);
}

function snippet(text, words) {
  const lower = text.toLowerCase();
  const first = Math.min(...words.map((word) => lower.indexOf(word)).filter((at) => at >= 0));
  if (first === Infinity) return "";

  const start = first > 50 ? text.indexOf(" ", first - 50) + 1 : 0;
  const cut = (start > 0 ? "…" : "") + text.slice(start, start + 150).trim() + (start + 150 < text.length ? "…" : "");
  const pattern = new RegExp(words.map((word) => word.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")).join("|"), "gi");
  return escapeHtml(cut).replace(pattern, (match) => `<mark>${match}</mark>`);
}

function buildSearch() {
  document.body.insertAdjacentHTML(
    "beforeend",
    `<dialog class="finder" id="finder" aria-label="Search the manual">
       <label class="finder-field">
         ${SEARCH_ICON}
         <input id="finder-input" type="text" placeholder="Search the manual" spellcheck="false" autocomplete="off" />
         <kbd>Esc</kbd>
       </label>
       <div class="finder-results" id="finder-results"></div>
     </dialog>`,
  );

  const finder = document.getElementById("finder");
  const input = document.getElementById("finder-input");
  const results = document.getElementById("finder-results");
  let selected = 0;

  const resultLink = (url, title, where, text = "") =>
    `<a data-result href="${url}">
       <span class="title">${escapeHtml(title)}</span>
       <span class="where">${escapeHtml(where)}</span>
       ${text && `<span class="snippet">${text}</span>`}
     </a>`;

  function select(index) {
    const links = results.querySelectorAll("a[data-result]");
    if (links.length === 0) return;
    selected = (index + links.length) % links.length;
    links.forEach((link, i) => link.classList.toggle("selected", i === selected));
    links[selected].scrollIntoView({ block: "nearest" });
  }

  async function show() {
    const query = input.value.trim();
    if (query === "") {
      results.innerHTML = ["Supported Adapters", "Connecting Your Adapter", "Adapter or Port Not Listed"]
        .map(pageTitled)
        .map((page) => resultLink(page.url, page.title, page.section))
        .join("");
      select(0);
      return;
    }

    const parts = await loadParts();
    // The query may have changed while the pages loaded.
    if (query !== input.value.trim()) return;

    const words = wordsOf(query);
    const found = findParts(parts, words);
    if (found.length === 0) {
      results.innerHTML = `<p>Nothing in the manual matches “${escapeHtml(query)}”. You can <a href="${REPO}/issues">ask on GitHub</a>.</p>`;
      return;
    }

    results.innerHTML = found
      .map(({ page, heading, url, text }) =>
        heading
          ? resultLink(url, heading, `${page.section} / ${page.title}`, snippet(text, words))
          : resultLink(url, page.title, page.section, snippet(text, words)),
      )
      .join("");
    select(0);
  }

  function open() {
    if (finder.open) return;
    document.body.classList.remove("menu-open");
    input.value = "";
    finder.showModal();
    show();
    loadParts();
  }

  input.addEventListener("input", show);

  input.addEventListener("keydown", (event) => {
    if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      event.preventDefault();
      select(selected + (event.key === "ArrowDown" ? 1 : -1));
    } else if (event.key === "Enter") {
      results.querySelector("a.selected")?.click();
    }
  });

  results.addEventListener("click", (event) => {
    if (event.target.closest("a")) finder.close();
  });

  finder.addEventListener("click", (event) => {
    if (event.target === finder) finder.close();
  });

  for (const button of document.querySelectorAll("[data-open-search]")) button.addEventListener("click", open);

  document.addEventListener("keydown", (event) => {
    const typing = event.target.matches("input, textarea");
    const shortcut = (event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "k";
    if (shortcut || (event.key === "/" && !typing)) {
      event.preventDefault();
      open();
    }
  });
}

/* ---------- Start ---------- */

countView();
buildBanner();
buildBar();
buildNav();
buildFooter();
buildSearch();

// Everything below needs the page's text.
loadArticle().then(() => {
  showPlace();
  buildTopics();
  frameArticle();
  buildOutline();
  showContributors();
  finishContent();

  if (location.hash) document.getElementById(decodeURIComponent(location.hash.slice(1)))?.scrollIntoView();
});
