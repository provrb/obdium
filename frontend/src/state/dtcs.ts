// Trouble codes: the scanned codes, what each one means, and explanations
// for this specific car from the AI service picked in Preferences (an API
// with the user's key, or an installed agent app). Explanations an agent
// sends over MCP show up here too.

import { saveFile, whyNotSaved } from "../lib/saveFile";
import { createStore } from "../lib/store";
import { emit, invoke, listen, writeText } from "../tauri";
import { connection, isConnected } from "./connection";
import { endNotice, notify } from "./notifications";
import { settings } from "./settings";
import { goToScreen, ui } from "./ui";

export const STATUSES = ["STORED", "PENDING", "PERMANENT"] as const;
export type DtcStatus = (typeof STATUSES)[number];

/** Built into OBDium for standard codes: no AI, no network. */
export interface CodeGuide {
  summary: string;
  /** Most likely first. */
  causes: { likelihood: "high" | "medium" | "low"; cause: string }[];
  symptoms: string[];
}

export interface Dtc {
  name: string;
  status: DtcStatus;
  description?: string | null;
  location?: string | null;
  statusMeaning?: string | null;
  offline?: { system?: string; area?: string; generic?: boolean } | null;
  guide?: CodeGuide | null;
}

/** A code from OBDium's own list, not read from a car. */
export type CodeMatch = Pick<Dtc, "name" | "description" | "offline" | "guide">;

/** Finds codes by their start or by words. None for anything too short. */
export const lookUpCodes = (query: string) =>
  invoke<CodeMatch[]>("look_up_codes", { query }).catch((error) => {
    console.error("look_up_codes:", error);
    return [] as CodeMatch[];
  });

/** What the car answered to the clear request. */
export type ClearOutcome = "cleared" | "refused" | "wrongConditions" | "partly" | "noAnswer" | "demoMode";

export interface FreezeFrame {
  code: string;
  readings?: { name: string; value: string }[];
}

export interface Explanation {
  summary?: string;
  severity?: "low" | "moderate" | "high" | string;
  drive_advice?: string;
  likely_causes?: { cause?: string; detail?: string }[];
  checks?: string[];
  vehicle_notes?: string;
  confidence?: string;
}

export interface ShownExplanation {
  code: string;
  explanation: Explanation;
  source?: string;
  by?: string;
  at?: number;
}

export interface AiProvider {
  id: string;
  name: string;
  kind: "api" | "app" | string;
  ready: boolean;
  needsSignIn?: boolean;
  keyUrl?: string;
  keyHint?: string;
  model?: string;
}

const PROVIDER_KEY = "obdium.aiProvider";
const STORE_KEY = "obdium.dtcExplanations";
/** As sent by the backend. */
export const NOT_SIGNED_IN = "Claude Code isn't signed in.";

function readProvider(): string | null {
  try {
    return localStorage.getItem(PROVIDER_KEY);
  } catch {
    return null;
  }
}

// Explanations are kept per vehicle and code, so opening a code again
// doesn't ask (or pay) again.
function readSaved(): Record<string, ShownExplanation> {
  try {
    return JSON.parse(localStorage.getItem(STORE_KEY) || "{}");
  } catch {
    return {};
  }
}

export const dtcs = createStore({
  /** As sent by the backend's update-dtcs. */
  codes: [] as Dtc[],
  /** A scan has finished in this connection, or the last one if none is open. */
  scanned: false,
  scanning: false,
  /** Waiting for the car to answer a clear request. */
  clearing: false,
  /** Stays on screen until the next scan. */
  clearOutcome: null as ClearOutcome | null,
  filter: "all" as "all" | DtcStatus,
  /** "P0300|STORED" */
  openRows: new Set<string>(),
  /** Codes waiting on the AI service. */
  explaining: new Set<string>(),
  /** Code -> the explanation written so far. */
  partials: new Map<string, Explanation>(),
  /** Code -> message. */
  errors: new Map<string, string>(),
  /** Code whose setup popup is showing. */
  keySetupFor: null as string | null,
  /** Code to explain once a key is saved or sign-in is done. */
  explainAfterKey: null as string | null,
  /** Id of the app whose browser sign-in is in progress. */
  signingIn: null as string | null,
  providers: [] as AiProvider[],
  aiStatusReceived: false,
  /** Shown under the Preferences key fields when the backend reports one. */
  aiError: null as string | null,
  chosenProvider: readProvider(),
  /** Make, model and year once the VIN is decoded. */
  vehicle: null as { make: string; model: string; year: number | null } | null,
  /** From the last scan. */
  freezeFrame: null as FreezeFrame | null,
  /** When the last scan finished. */
  scannedAt: null as Date | null,
  saved: readSaved(),
});

const hideAi = () => settings.get().values.hideAi;

// ---------------------------------------------------------------- helpers

export const rowId = (dtc: Dtc) => `${dtc.name}|${dtc.status}`;
const known = (value: string | null | undefined) => Boolean(value) && value !== "??";
export const titleCase = (text: string) => text.toLowerCase().replace(/(^|[\s-])\S/g, (c) => c.toUpperCase());
export const sentence = (text: string) => text.charAt(0).toUpperCase() + text.slice(1);
export const hasDescription = (dtc: Pick<Dtc, "description">) => Boolean(dtc.description) && dtc.description!.toLowerCase() !== "none";
export const knownMake = () => {
  const make = dtcs.get().vehicle?.make;
  return known(make) ? titleCase(make!) : null;
};

// Some titles are one maker's meaning of a code that means something else on
// other makes: "Ford: SCP (J1850) Invalid or Missing Data for Engine RPM".
// Keep in step with MAKER_BRANDS in backend/src/explain.rs.
const MAKER_BRANDS: Record<string, string[]> = {
  Ford: ["FORD", "LINCOLN", "MERCURY"],
  GM: ["CHEVROLET", "GMC", "BUICK", "CADILLAC", "PONTIAC", "OLDSMOBILE", "SATURN", "HUMMER", "HOLDEN", "OPEL", "VAUXHALL"],
};
const MAKER_LABEL = new RegExp(`^(${Object.keys(MAKER_BRANDS).join("|")}): (.+)$`);

/** "Ford: …" -> { maker: "Ford", meaning: "…" }. Null for any other title. */
export function makerMeaning(description: string | null | undefined): { maker: string; meaning: string } | null {
  const match = MAKER_LABEL.exec(description ?? "");
  return match ? { maker: match[1], meaning: match[2] } : null;
}

/** Whether a make from the VIN ("Lincoln", "Vauxhall / Opel") is one of the maker's brands. */
export const isMakersCar = (maker: string, make: string) =>
  make
    .toUpperCase()
    .split(/[^A-Z0-9]+/)
    .some((word) => (MAKER_BRANDS[maker] ?? []).includes(word));

/** A title that is another maker's meaning, on a car whose make is known. */
export function otherMakersMeaning(code: Pick<Dtc, "description">, make = knownMake()) {
  const labelled = makerMeaning(code.description);
  return labelled && make && !isMakersCar(labelled.maker, make) ? labelled : null;
}

/** The title to show for a code on this car. Another maker's meaning is
 *  never shown as if it were what the code means here. */
export function codeTitle(code: Pick<Dtc, "description">, make = knownMake()): string {
  if (!hasDescription(code)) return "No description available";
  if (otherMakersMeaning(code, make)) return "Meaning depends on the maker";
  const labelled = makerMeaning(code.description);
  // On the maker's own car its meaning is the description; without a car,
  // "Ford: …" says whose meaning it is.
  return labelled && make ? labelled.meaning : code.description!;
}

/** What to say about a code whose meaning depends on the maker, or null.
 *  `lookup`: a code from OBDium's list, not read from this car. */
export function makerNote(code: Pick<Dtc, "description" | "offline" | "guide">, lookup = false, make = knownMake()): string | null {
  const other = otherMakersMeaning(code, make);
  if (other) {
    const details = code.guide ? ` The details below are ${other.maker}'s.` : "";
    return `OBDium only has ${other.maker}'s meaning for this code: ${other.meaning}. ${make} may use it for something else.${details}`;
  }
  if (!code.offline || code.offline.generic) return null;
  if (lookup || !hasDescription(code)) return `Each manufacturer defines this code differently. Look it up for ${make ?? "your make"}.`;
  return `Each manufacturer defines this code differently. The description above may be wrong for ${make ?? "your car"}.`;
}

/** "2013 Volkswagen Golf", or null before the VIN is decoded. */
export function carName(): string | null {
  const vehicle = dtcs.get().vehicle;
  if (!vehicle || !known(vehicle.make)) return null;
  return [vehicle.year, titleCase(vehicle.make), known(vehicle.model) ? vehicle.model : null].filter(Boolean).join(" ");
}

const vehicleKey = () => {
  const vehicle = dtcs.get().vehicle;
  return vehicle ? `${vehicle.year}|${vehicle.make}|${vehicle.model}`.toUpperCase() : "UNKNOWN";
};

export const explanationFor = (code: string): ShownExplanation | undefined => dtcs.get().saved[`${vehicleKey()}|${code}`];

function storeExplanation(shown: ShownExplanation) {
  const saved = { ...dtcs.get().saved, [`${vehicleKey()}|${shown.code}`]: { ...shown, at: Date.now() } };
  dtcs.set({ saved });
  try {
    localStorage.setItem(STORE_KEY, JSON.stringify(saved));
  } catch {
    // Storage unavailable: keep it for this session only.
  }
}

export function currentProvider(): AiProvider {
  const { providers, chosenProvider } = dtcs.get();
  return (
    providers.find((p) => p.id === chosenProvider) ||
    providers.find((p) => p.ready) ||
    providers[0] || { id: "claude", name: "Claude", kind: "api", ready: false }
  );
}

export function chooseProvider(id: string) {
  dtcs.set({ chosenProvider: id, aiError: null });
  try {
    localStorage.setItem(PROVIDER_KEY, id);
  } catch {
    // Not remembered across restarts.
  }
}

export const providerLabel = (p: AiProvider) => `${p.name} (${p.kind === "api" ? "API key" : "installed app"})`.toUpperCase();

// The car saves one snapshot of its sensors when a code is set (the freeze
// frame). It belongs to the stored code that caused it.
export function freezeFrameFor(dtc: Dtc): FreezeFrame | null {
  const freezeFrame = dtcs.get().freezeFrame;
  if (!freezeFrame || freezeFrame.code !== dtc.name || dtc.status !== "STORED") return null;
  return freezeFrame.readings?.length ? freezeFrame : null;
}

export const SEVERITY: Record<string, string> = {
  low: "Low priority. It can wait.",
  moderate: "Fix soon.",
  high: "Fix now. It can cause damage or make the car unsafe.",
};

const ORDER: Record<string, number> = { STORED: 0, PERMANENT: 1, PENDING: 2 };
export const byStatusThenCode = (a: { status: string; name?: string; code?: string }, b: typeof a) =>
  ORDER[a.status] - ORDER[b.status] || (a.name ?? a.code ?? "").localeCompare(b.name ?? b.code ?? "");

// -------------------------------------------------------------- the rows

export function toggleRow(id: string) {
  const openRows = new Set(dtcs.get().openRows);
  if (openRows.has(id)) openRows.delete(id);
  else openRows.add(id);
  dtcs.set({ openRows });
}

function without<K, V>(map: Map<K, V>, key: K) {
  const next = new Map(map);
  next.delete(key);
  return next;
}

function withoutItem<T>(set: Set<T>, item: T) {
  const next = new Set(set);
  next.delete(item);
  return next;
}

// ---------------------------------------------------------- explanations

/** The code the setup popup is open for. */
export function setupCode(): string | null {
  // The popup shows for the code whose EXPLAIN was pressed while no AI
  // service was ready, or for one that just failed because the app's
  // sign-in expired.
  if (hideAi()) return null;
  const { keySetupFor, errors } = dtcs.get();
  if (keySetupFor) return keySetupFor;
  if (!currentProvider().needsSignIn) return null;
  for (const [code, error] of errors) if (error === NOT_SIGNED_IN) return code;
  return null;
}

export function closeSetup() {
  const code = setupCode();
  dtcs.set(({ errors }) => ({
    keySetupFor: null,
    explainAfterKey: null,
    signingIn: null,
    errors: code ? without(errors, code) : errors,
  }));
}

export function explain(code: string, again = false) {
  dtcs.set(({ errors }) => ({ errors: without(errors, code) }));
  const provider = currentProvider();
  if (!provider.ready) {
    dtcs.set({ keySetupFor: code });
    return;
  }

  if (again) {
    const saved = { ...dtcs.get().saved };
    delete saved[`${vehicleKey()}|${code}`];
    dtcs.set({ saved });
  }
  dtcs.set(({ partials, explaining }) => ({
    keySetupFor: null,
    partials: without(partials, code),
    explaining: new Set(explaining).add(code),
  }));
  emit("explain-dtc", { code, provider: provider.id });
}

/** From the setup popup: save the pasted key, then explain `code`. */
export function saveKeyAndExplain(code: string, key: string) {
  dtcs.set({ explainAfterKey: code });
  emit("set-api-key", { provider: currentProvider().id, key });
}

/** Installed but signed out: open the app's own sign-in page, then explain. */
export function signInAndExplain(code: string) {
  const provider = currentProvider();
  dtcs.set(({ errors }) => ({ errors: without(errors, code), explainAfterKey: code, signingIn: provider.id }));
  emit("ai-sign-in", { provider: provider.id });
}

// The explanation so far, a few times a second while it is being written.
listen<{ code: string; explanation: Explanation | null }>("dtc-explanation-partial", ({ code, explanation }) => {
  if (!dtcs.get().explaining.has(code) || !explanation) return;
  dtcs.set(({ partials }) => ({ partials: new Map(partials).set(code, explanation) }));
});

listen<ShownExplanation>("dtc-explanation", (shown) => {
  storeExplanation(shown);
  const dtc = dtcs.get().codes.find((c) => c.name === shown.code);
  dtcs.set(({ partials, explaining, errors, openRows }) => ({
    partials: without(partials, shown.code),
    explaining: withoutItem(explaining, shown.code),
    errors: without(errors, shown.code),
    // An agent may explain a code the user hasn't opened; open it.
    openRows: dtc ? new Set(openRows).add(rowId(dtc)) : openRows,
  }));

  if (shown.source === "agent" && !hideAi()) {
    notify({
      key: `explained-${shown.code}`,
      kind: "done",
      text: `Your agent explained ${shown.code}.`,
      action: {
        label: "View",
        run: () => {
          goToScreen("view-dtcs");
          // Finds it among the car's codes, or in the built-in list.
          if (ui.get().screen === "view-dtcs") ui.set({ searchText: shown.code });
        },
      },
    });
  }
});

listen<{ code: string; error: string }>("dtc-explanation-error", ({ code, error }) => {
  dtcs.set(({ partials, explaining, errors }) => ({
    explaining: withoutItem(explaining, code),
    partials: without(partials, code),
    errors: new Map(errors).set(code, error),
  }));
  // A sign-in can expire after the app last checked; look again so the
  // SIGN IN button is offered.
  if (error === NOT_SIGNED_IN) emit("get-ai-status");
});

listen<{ providers?: AiProvider[]; error?: string | null }>("ai-status", (status) => {
  const wasSigningIn = dtcs.get().signingIn !== null;
  dtcs.set({
    providers: status.providers || [],
    aiStatusReceived: true,
    signingIn: null,
    aiError: status.error || null,
  });

  // Finish what the setup popup started.
  const code = dtcs.get().explainAfterKey;
  if (!code) return;
  dtcs.set({ explainAfterKey: null });
  if (!status.error && currentProvider().ready) {
    dtcs.set({ keySetupFor: null });
    explain(code);
    return;
  }
  const message = status.error || (wasSigningIn ? "Sign-in didn't finish. Try again." : "Could not save your key.");
  dtcs.set(({ errors }) => ({ errors: new Map(errors).set(code, message) }));
});

// The backend starts listening a moment after the page loads.
const aiPoll = setInterval(() => {
  if (dtcs.get().aiStatusReceived) {
    clearInterval(aiPoll);
    return;
  }
  emit("get-ai-status");
}, 700);

// ------------------------------------------------------------- scanning

// Sent just before the codes of a scan.
listen<FreezeFrame | null>("freeze-frame", (payload) => dtcs.set({ freezeFrame: payload || null }));

listen<Dtc[] | null>("update-dtcs", (payload) => {
  // Null: the car didn't answer. That isn't a car without codes.
  if (!Array.isArray(payload)) {
    const asked = dtcs.get().scanning;
    dtcs.set({ scanning: false });
    if (asked && isConnected()) notify({ key: "scan", kind: "problem", text: "Couldn't read the codes.", why: "Your car didn't answer. Check that the ignition is on, then scan again." });
    return;
  }
  const codes = payload;
  const openRows = new Set(dtcs.get().openRows);
  // Open the only code straight away; it's what the user wants to read.
  if (codes.length === 1) openRows.add(rowId(codes[0]));
  endNotice("scan");
  dtcs.set({ codes, scanned: true, scanning: false, scannedAt: new Date(), openRows });

  if (settings.get().values.saveDtcs) exportDtcs(true);
});

// Sent after the codes when a computer's answer came back broken. Its codes
// were left out rather than guessed.
listen("dtcs-incomplete", () => {
  if (isConnected()) notify({ key: "scan", kind: "problem", text: "Some codes may be missing.", why: "One of the car's computers sent a broken answer, so its codes were left out. Scan again." });
});

listen<{ make: string; model: string; year: number | null }>("vehicle-details", ({ make, model, year }) => {
  dtcs.set({ vehicle: { make, model, year } });
});

// Codes stay on screen after disconnecting, so they can be read, explained
// and exported away from the car. They belong to one car, though: a new
// connection starts with none.
let wasConnected = false;
connection.subscribe(() => {
  const { connected } = connection.get();
  if (connected === wasConnected) return;
  wasConnected = connected;
  if (!connected) {
    // Whatever the car was asked last, it won't answer now.
    dtcs.set({ scanning: false, clearing: false });
    return;
  }
  dtcs.set({
    codes: [],
    scanned: false,
    scannedAt: null,
    scanning: false,
    clearing: false,
    clearOutcome: null,
    vehicle: null,
    freezeFrame: null,
    openRows: new Set(),
    explaining: new Set(),
    partials: new Map(),
    errors: new Map(),
    keySetupFor: null,
  });
});

export function scan() {
  if (!isConnected()) return;
  dtcs.set({ scanning: true, freezeFrame: null, clearOutcome: null });
  emit("get-dtcs");
}

/** Only ever called from the Clear codes dialog, after the user confirms. */
export function clearDtcs() {
  if (!isConnected()) return;
  dtcs.set({ clearing: true, clearOutcome: null });
  emit("clear-dtcs");
}

// Null means the car cleared its codes; anything else says why it didn't.
listen<Exclude<ClearOutcome, "cleared"> | null>("clear-dtcs-result", (failure) => {
  if (!dtcs.get().clearing) return;
  const outcome = failure ?? "cleared";
  // After a plain no, the list is still right. Otherwise read it again.
  const rescan = outcome === "cleared" || outcome === "partly" || outcome === "noAnswer";
  dtcs.set({ clearing: false, clearOutcome: outcome, scanning: rescan });
  if (rescan) setTimeout(() => isConnected() && emit("get-dtcs"), 1500);
});

// --------------------------------------------------------------- export

function exportRows() {
  return dtcs.get().codes.map((dtc) => {
    const shown = hideAi() ? null : explanationFor(dtc.name);
    return {
      code: dtc.name,
      status: dtc.status,
      description: hasDescription(dtc) ? dtc.description : null,
      system: dtc.offline?.system || dtc.location,
      area: dtc.offline?.area ?? null,
      generic: dtc.offline?.generic ?? null,
      freezeFrame: freezeFrameFor(dtc)?.readings ?? null,
      explanation: shown ? { from: shown.by || shown.source, ...shown.explanation } : null,
    };
  });
}

// A plain text report to hand to a mechanic or paste into a forum post.
function textReport() {
  const { codes, scannedAt } = dtcs.get();
  const lines: string[] = [];
  const rule = (title: string) => lines.push("", title, "-".repeat(title.length));
  // Wraps at about 76 characters so it reads well anywhere. A `marker`
  // ("1. ") starts the first line, and later lines line up after it.
  const wrap = (text: unknown, indent: string, marker = "") => {
    const words = String(text).split(/\s+/).filter(Boolean);
    let prefix = indent + marker;
    let line = "";
    for (const word of words) {
      if (line && (prefix + line + " " + word).length > 76) {
        lines.push(prefix + line);
        prefix = indent + " ".repeat(marker.length);
        line = word;
      } else {
        line = line ? `${line} ${word}` : word;
      }
    }
    if (line) lines.push(prefix + line);
  };

  lines.push("OBDium trouble code report");
  const car = carName();
  if (car) lines.push(`Vehicle: ${car}`);
  const when = scannedAt || new Date();
  lines.push(`Scanned: ${when.toLocaleString(undefined, { dateStyle: "medium", timeStyle: "short" })}`);

  const counts = STATUSES.map((s) => `${codes.filter((c) => c.status === s).length} ${s.toLowerCase()}`);
  lines.push(`Codes: ${codes.length ? counts.join(", ") : "none"}`);

  const rows = exportRows().sort(byStatusThenCode);

  for (const status of ["STORED", "PENDING", "PERMANENT"]) {
    const group = rows.filter((row) => row.status === status);
    if (!group.length) continue;
    rule(`${status} CODES`);
    for (const row of group) {
      lines.push("");
      lines.push(`${row.code}  ${row.description || "No description available"}`);
      const where = [row.system, row.area && sentence(row.area)].filter(Boolean).join(", ");
      if (where) lines.push(`        ${where}${row.generic === false ? " (manufacturer-specific code)" : ""}`);

      if (row.freezeFrame) {
        lines.push("        When this code was set:");
        const width = Math.max(...row.freezeFrame.map((r) => r.name.length));
        for (const r of row.freezeFrame) lines.push(`          ${r.name.padEnd(width)}  ${r.value}`);
      }

      const e = row.explanation;
      if (e) {
        lines.push(`        Explanation (${e.from || "AI"}, check before replacing parts):`);
        wrap(e.summary, "          ");
        const severity = SEVERITY[e.severity ?? ""];
        if (severity || e.drive_advice) wrap([severity, e.drive_advice].filter(Boolean).join(" "), "          ");
        if (e.likely_causes?.length) {
          lines.push("          Likely causes:");
          e.likely_causes.forEach((c, i) => wrap(`${c.cause}: ${c.detail}`, "            ", `${i + 1}. `));
        }
        if (e.checks?.length) {
          lines.push("          Check first:");
          e.checks.forEach((c, i) => wrap(c, "            ", `${i + 1}. `));
        }
        if (e.vehicle_notes?.trim()) wrap(`Notes: ${e.vehicle_notes}`, "          ");
      }
    }
  }

  lines.push("", "Made with OBDium.");
  return lines.join("\n") + "\n";
}

export async function exportDtcs(autoSave: boolean) {
  // Saving after every scan (Preferences) keeps the JSON log it always has.
  if (autoSave) {
    try {
      await writeText("./dtc_log.json", JSON.stringify(exportRows(), null, 2));
    } catch (error) {
      notify({ key: "save-scan", kind: "problem", text: "Couldn't save this scan to dtc_log.json.", why: whyNotSaved(error) });
    }
    return;
  }

  await saveFile({
    title: "Export trouble codes",
    defaultPath: "trouble_codes.txt",
    filters: [
      { name: "Report (text)", extensions: ["txt"] },
      { name: "JSON (for other tools)", extensions: ["json"] },
    ],
    what: "the report",
    saved: "Report saved.",
    content: (path) => (/\.json$/i.test(path) ? JSON.stringify(exportRows(), null, 2) : textReport()),
  });
}
