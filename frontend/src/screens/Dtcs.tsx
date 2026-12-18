import { useEffect, useRef, useState, type KeyboardEvent, type ReactNode } from "react";
import { Dropdown } from "../components/Dropdown";
import { Dialog } from "../../prototype/shell/Dialog";
import { NotConnected } from "../components/NotConnected";
import { scrollFade } from "../lib/scrollFade";
import { useStore } from "../lib/store";
import {
  NOT_SIGNED_IN,
  SEVERITY,
  STATUSES,
  byStatusThenCode,
  carName,
  chooseProvider,
  clearDtcs,
  closeSetup,
  currentProvider,
  dtcs,
  explain,
  explanationFor,
  exportDtcs,
  freezeFrameFor,
  hasDescription,
  lookUpCodes,
  knownMake,
  providerLabel,
  rowId,
  saveKeyAndExplain,
  scan,
  sentence,
  setupCode,
  signInAndExplain,
  toggleRow,
  type ClearOutcome,
  type CodeGuide,
  type CodeMatch,
  type Dtc,
  type Explanation,
  type FreezeFrame,
  type ShownExplanation,
} from "../state/dtcs";
import { connection } from "../state/connection";
import { settings } from "../state/settings";
import { reportMatches, useSearchQuery } from "../state/ui";
import { emit, openInBrowser } from "../tauri";
import { Screen } from "./Screen";

const FILTERS = [
  { filter: "all", label: "All" },
  { filter: "STORED", label: "Stored" },
  { filter: "PENDING", label: "Pending" },
  { filter: "PERMANENT", label: "Permanent" },
] as const;

function codeMeta(dtc: Pick<Dtc, "offline" | "location">) {
  const parts = [dtc.offline?.system || dtc.location];
  if (dtc.offline?.area) parts.push(sentence(dtc.offline.area));
  return parts.filter(Boolean).join(" · ");
}

export function Dtcs() {
  const s = useStore(dtcs, (state) => state);
  const hideAi = useStore(settings, (state) => state.values.hideAi);
  const connected = useStore(connection, (state) => state.connected);
  const quiet = useStore(connection, (state) => state.vehicleQuiet);
  const [clearing, setClearing] = useState(false);
  const query = useSearchQuery("view-dtcs");
  const listRef = useRef<HTMLDivElement>(null);
  useEffect(() => scrollFade(listRef.current), []);
  const inCar = new Set(s.codes.map((dtc) => dtc.name));
  const lookup = useCodeLookup(query).filter((code) => !inCar.has(code.name));

  const counts: Record<string, number> = { all: s.codes.length, STORED: 0, PENDING: 0, PERMANENT: 0 };
  for (const dtc of s.codes) counts[dtc.status] = (counts[dtc.status] || 0) + 1;

  const visible = s.codes.filter((dtc) => s.filter === "all" || dtc.status === s.filter).sort(byStatusThenCode);

  // The search looks at a row's text as shown, open rows included, as before
  // the port; so count after the rows are on screen.
  useEffect(() => {
    const rows = listRef.current?.querySelectorAll<HTMLElement>(".dtc-row:not(.lookup)") ?? [];
    let matches = 0;
    for (const row of rows) {
      const match = (row.textContent ?? "").toUpperCase().includes(query);
      row.style.display = match ? "" : "none";
      if (match) matches++;
    }
    reportMatches("view-dtcs", matches + lookup.length);
  });

  let summary: string;
  if (quiet) summary = "Your car isn't responding. Turn the ignition on to scan.";
  else if (!s.scanned) summary = "Scan for diagnostic trouble codes";
  else if (s.codes.length === 0) summary = "No codes found";
  else summary = STATUSES.map((status) => `${counts[status]} ${status}`).join(" | ");

  const popupCode = setupCode();

  return (
    <Screen id="view-dtcs">
      <div id="dtc-header" className="screen-label">
        {`Trouble codes (${s.codes.length})`}
      </div>
      <div className="connection-details" id="dtc-summary">
        {summary}
      </div>

      <div className="pid-toolbar dtc-toolbar">
        <button className="btn primary" id="dtc-scan-button" disabled={s.scanning || s.clearing || !connected || quiet} onClick={scan}>
          {s.scanning ? "Scanning…" : "Scan"}
        </button>
        <button className="btn" id="dtc-clear-button" disabled={s.scanning || s.clearing || !connected || quiet} onClick={() => setClearing(true)}>
          {s.clearing ? "Clearing…" : "Clear codes"}
        </button>
        <button className="btn" id="dtc-log-file" disabled={s.codes.length === 0} onClick={() => exportDtcs(false)}>
          Export
        </button>
        <div className="pid-filters" id="dtc-filters">
          {FILTERS.map(({ filter, label }) => (
            <button
              key={filter}
              className={s.filter === filter ? "pid-filter active" : "pid-filter"}
              data-filter={filter}
              onClick={() => dtcs.set({ filter })}
            >
              {label} <span className="pid-filter-count" data-count={filter}>{counts[filter] ?? 0}</span>
            </button>
          ))}
        </div>
      </div>

      {s.clearOutcome && <ClearResult outcome={s.clearOutcome} codes={s.codes} scanning={s.scanning} />}

      {s.codes.length === 0 &&
        query === "" &&
        !(quiet && !s.scanned) &&
        (connected ? (
          <div className={s.scanned ? "dtc-empty all-clear" : "dtc-empty"} id="dtc-empty">
            {s.scanned ? "NO CODES STORED, PENDING OR PERMANENT." : "PRESS SCAN TO READ YOUR CAR'S CODES."}
          </div>
        ) : (
          <NotConnected>Connect to your car to read its trouble codes. To look up a code without a car, type it in the search box.</NotConnected>
        ))}
      <div id="dtc-list" className="dtc-list fades" ref={listRef}>
        {visible.map((dtc) => (
          <DtcRow key={rowId(dtc)} dtc={dtc} open={s.openRows.has(rowId(dtc))} hideAi={hideAi} popupCode={popupCode} />
        ))}
        {lookup.length > 0 && (
          <div className="dtc-lookup-head">
            <div className="dtc-section-title">CODE LOOKUP</div>
            <p>From OBDium's list of codes. Not read from a car.{lookup.length >= 20 && " Showing the first 20. Type more to narrow it down."}</p>
          </div>
        )}
        {lookup.map((code) => (
          <LookupRow key={code.name} code={code} exact={code.name === query} />
        ))}
      </div>

      {popupCode && <SetupPopup code={popupCode} />}
      {clearing && <ClearDialog close={() => setClearing(false)} />}
    </Screen>
  );
}

/** Codes matching the search in OBDium's own list. Works without a car. */
function useCodeLookup(query: string): CodeMatch[] {
  const [found, setFound] = useState<CodeMatch[]>([]);
  useEffect(() => {
    if (query.length < 2) {
      setFound([]);
      return;
    }
    let stale = false;
    const timer = setTimeout(() => void lookUpCodes(query).then((codes) => !stale && setFound(codes)), 120);
    return () => {
      stale = true;
      clearTimeout(timer);
    };
  }, [query]);
  return found;
}

const CLEAR_RESULT: Record<ClearOutcome, string> = {
  cleared: "The car cleared its codes.",
  partly: "Some of the car's computers cleared their codes. Others refused.",
  refused: "The car refused to clear its codes. Nothing was cleared.",
  wrongConditions: "The car refused to clear its codes. Turn the engine off, leave the ignition on, and try again.",
  noAnswer: "The car did not answer, so the codes may not be cleared.",
  demoMode: "Demo mode has no car to clear. The recorded codes stay.",
};

// On the page, not in a notification: those disappear, and can be switched off.
function ClearResult({ outcome, codes, scanning }: { outcome: ClearOutcome; codes: Dtc[]; scanning: boolean }) {
  let left = "";
  if (scanning) left = " Checking what is left.";
  else if (outcome === "cleared" && codes.some((dtc) => dtc.status !== "PERMANENT")) left = " The codes below came back, so the fault is still there.";
  else if (outcome === "cleared" && codes.length > 0) left = " Permanent codes stay until the car re-runs the test and passes.";
  return (
    <p className={outcome === "cleared" ? "dtc-clear-result" : "dtc-clear-result failed"} id="dtc-clear-result" role="status">
      {CLEAR_RESULT[outcome] + left}
    </p>
  );
}

// Clearing can't be undone and has effects people don't expect, so it says
// what they are first.
function ClearDialog({ close }: { close: () => void }) {
  const connected = useStore(connection, (s) => s.connected);
  return (
    <Dialog title="Clear trouble codes?" close={close}>
      <p>This turns the check engine light off. It does not fix anything. If the fault is still there, the light comes back.</p>
      <ul className="dtc-clear-list">
        <li>The readings saved with the codes are erased. Export the codes first if you still need them.</li>
        <li>The emissions readiness tests start over. You can fail an inspection until they finish, which can take days of driving.</li>
      </ul>
      <p>Turn the ignition on and leave the engine off. Many cars refuse to clear codes while it is running.</p>
      <footer>
        <button className="btn" onClick={close}>
          Cancel
        </button>
        <button
          className="btn primary"
          id="dtc-clear-confirm"
          disabled={!connected}
          onClick={() => {
            clearDtcs();
            close();
          }}
        >
          Clear codes
        </button>
      </footer>
    </Dialog>
  );
}

// ------------------------------------------------------------------ rows

const CopyIcon = () => (
  <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
    <rect x="9" y="9" width="12" height="12" rx="2" />
    <path d="M5 15V5a2 2 0 0 1 2-2h10" />
  </svg>
);

const CopiedIcon = () => (
  <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.5" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
    <path d="M5 12l5 5 9-10" />
  </svg>
);

// Copies the code (e.g. "P0301") without opening or closing the row.
function CopyButton({ code }: { code: string }) {
  const [state, setState] = useState<"idle" | "copied" | "failed">("idle");

  return (
    <button
      className={state === "idle" ? "dtc-copy" : `dtc-copy ${state}`}
      title={state === "copied" ? "Copied" : state === "failed" ? "Couldn't copy" : `Copy ${code}`}
      aria-label={`Copy ${code}`}
      onClick={async (event) => {
        event.stopPropagation();
        let copied = true;
        try {
          await navigator.clipboard.writeText(code);
        } catch {
          copied = false;
        }
        setState(copied ? "copied" : "failed");
        setTimeout(() => setState("idle"), 1200);
      }}
    >
      {state === "copied" ? <CopiedIcon /> : <CopyIcon />}
    </button>
  );
}

function DtcRow({ dtc, open, hideAi, popupCode }: { dtc: Dtc; open: boolean; hideAi: boolean; popupCode: string | null }) {
  const id = rowId(dtc);
  const onKey = (event: KeyboardEvent<HTMLDivElement>) => {
    if (event.target !== event.currentTarget || (event.key !== "Enter" && event.key !== " ")) return;
    event.preventDefault();
    toggleRow(id);
  };

  return (
    <div className={`dtc-row status-${dtc.status.toLowerCase()}${open ? " open" : ""}`}>
      {/* A div acting as a button, so the copy button can sit inside it. */}
      <div className="dtc-row-head" role="button" tabIndex={0} aria-expanded={open} onClick={() => toggleRow(id)} onKeyDown={onKey}>
        <span className="dtc-letter">{dtc.name.charAt(0)}</span>
        <span className="dtc-code-box">
          <span className="dtc-code">{dtc.name}</span>
          <CopyButton code={dtc.name} />
        </span>
        <span className="dtc-row-text">
          <span className="dtc-desc">{hasDescription(dtc) ? dtc.description : "No description available"}</span>
          <span className="dtc-meta">{codeMeta(dtc)}</span>
        </span>
        <span className="dtc-tag">{sentence(dtc.status.toLowerCase())}</span>
        <span className="dtc-chevron"></span>
      </div>
      {open && <DtcDetail dtc={dtc} hideAi={hideAi} popupCode={popupCode} />}
    </div>
  );
}

/** A code from the list: no status, no freeze frame, and nothing for the AI,
 *  which explains codes read from this car. */
function LookupRow({ code, exact }: { code: CodeMatch; exact: boolean }) {
  const [toggled, setToggled] = useState<boolean | null>(null);
  const open = toggled ?? exact;
  return (
    <div className={open ? "dtc-row lookup open" : "dtc-row lookup"}>
      <div
        className="dtc-row-head"
        role="button"
        tabIndex={0}
        aria-expanded={open}
        onClick={() => setToggled(!open)}
        onKeyDown={(event) => {
          if (event.target !== event.currentTarget || (event.key !== "Enter" && event.key !== " ")) return;
          event.preventDefault();
          setToggled(!open);
        }}
      >
        <span className="dtc-letter">{code.name.charAt(0)}</span>
        <span className="dtc-code-box">
          <span className="dtc-code">{code.name}</span>
          <CopyButton code={code.name} />
        </span>
        <span className="dtc-row-text">
          <span className="dtc-desc">{hasDescription(code) ? code.description : "No description available"}</span>
          <span className="dtc-meta">{codeMeta(code)}</span>
        </span>
        <span className="dtc-chevron"></span>
      </div>
      {open && (
        <div className="dtc-detail">
          {code.offline && !code.offline.generic && (
            <p className="dtc-facts dtc-facts-note">
              Each manufacturer defines this code differently. Look it up for your make.
            </p>
          )}
          <GmNote code={code} />
          {code.guide && <Guide guide={code.guide} />}
        </div>
      )}
    </div>
  );
}

/** "... (GM: Left Front Wheel Speed Sensor)": GM numbers some codes its own way. */
function GmNote({ code }: { code: CodeMatch }) {
  const onGm = /\(GM: (.+)\)$/.exec(code.description ?? "")?.[1];
  if (!onGm || !code.guide) return null;
  return (
    <p className="dtc-facts dtc-facts-note">{`On GM vehicles this code is for the ${onGm.toLowerCase()}. The causes below are for other makes.`}</p>
  );
}

function DtcDetail({ dtc, hideAi, popupCode }: { dtc: Dtc; hideAi: boolean; popupCode: string | null }) {
  const snapshot = freezeFrameFor(dtc);
  const manufacturerSpecific = Boolean(dtc.offline && !dtc.offline.generic);
  useStore(dtcs, (s) => s.saved);
  // An AI explanation is about this car, so it replaces the general one.
  const explained = !hideAi && Boolean(explanationFor(dtc.name));

  return (
    <div className="dtc-detail">
      {/* What OBDium knows without any AI: plain facts, one short paragraph. */}
      {(dtc.statusMeaning || manufacturerSpecific) && (
        <p className="dtc-facts">
          {dtc.statusMeaning}
          {manufacturerSpecific && (
            <>
              {" "}
              <span className="dtc-facts-note">
                {`Each manufacturer defines this code differently. The description above may be wrong for ${knownMake() ?? "your car"}.`}
              </span>
            </>
          )}
        </p>
      )}
      <GmNote code={dtc} />
      {snapshot && <FreezeFrameBox snapshot={snapshot} />}
      {dtc.guide && !explained && <Guide guide={dtc.guide} />}
      {/* Nothing AI is shown when it is switched off in Preferences. */}
      {!hideAi && (
        <div className="dtc-explain-slot" data-code={dtc.name}>
          <ExplanationArea dtc={dtc} popupCode={popupCode} />
        </div>
      )}
    </div>
  );
}

function FreezeFrameBox({ snapshot }: { snapshot: FreezeFrame }) {
  return (
    <section className="dtc-freeze">
      <div className="dtc-section-title">WHEN THIS CODE WAS SET</div>
      <p className="dtc-freeze-note">
        Sensor readings from the moment the car saved this code. Use them to recreate the conditions.
      </p>
      <dl className="dtc-freeze-grid">
        {snapshot.readings!.map((reading, index) => (
          <div className="dtc-freeze-item" key={`${reading.name}-${index}`}>
            <dt>{reading.name}</dt>
            <dd>{reading.value}</dd>
          </div>
        ))}
      </dl>
    </section>
  );
}

// ---------------------------------------------------------- explanations

const LIKELIHOOD = { high: "Most likely", medium: "Possible", low: "Less likely" };

/** What OBDium itself knows about a standard code: free, offline, no AI. */
function Guide({ guide }: { guide: CodeGuide }) {
  const [open, setOpen] = useState(false);
  return (
    <div className="dtc-answer">
      {guide.causes.length > 0 && (
        <Section title="LIKELY CAUSES">
          <ul className="dtc-causes">
            {guide.causes.map((c, index) => (
              <li key={index}>
                <span className="dtc-likelihood">{c.likelihood === guide.causes[index - 1]?.likelihood ? "" : LIKELIHOOD[c.likelihood]}</span>
                <span>{c.cause}</span>
              </li>
            ))}
          </ul>
        </Section>
      )}
      {guide.symptoms.length > 0 && (
        <Section title="WHAT YOU MAY NOTICE">
          <p>{guide.symptoms.join(". ")}.</p>
        </Section>
      )}
      <Section title="HOW THE CAR DECIDES">
        <p className={open ? undefined : "dtc-clamped"}>{guide.summary}</p>
        <button className="dtc-small-btn" aria-expanded={open} onClick={() => setOpen(!open)}>
          {open ? "Show less" : "Show more"}
        </button>
      </Section>
    </div>
  );
}

function ExplanationArea({ dtc, popupCode }: { dtc: Dtc; popupCode: string | null }) {
  const code = dtc.name;
  const explaining = useStore(dtcs, (s) => s.explaining.has(code));
  const partial = useStore(dtcs, (s) => s.partials.get(code));
  const error = useStore(dtcs, (s) => s.errors.get(code));
  useStore(dtcs, (s) => s.saved);
  useStore(dtcs, (s) => s.providers);
  const shown = explanationFor(code);

  if (explaining) {
    // Once the first words arrive, show the explanation as it is written.
    if (partial?.summary) return <ExplanationView dtc={dtc} shown={{ code, explanation: partial }} writing />;

    const car = carName();
    return (
      <div className="dtc-explaining">
        <span>{`Explaining ${code}${car ? ` for your ${car}` : ""} with ${currentProvider().name}…`}</span>
        <div className="dtc-progress"></div>
      </div>
    );
  }

  if (shown) return <ExplanationView dtc={dtc} shown={shown} />;

  const car = carName();
  const provider = currentProvider();
  return (
    <div className="dtc-explain">
      {/* While the setup popup is open for this code, it shows any error itself. */}
      {error && popupCode !== code && <p className="dtc-error">{error}</p>}
      <div className="dtc-explain-row">
        <button
          className={dtc.guide ? "btn dtc-primary" : "btn dtc-primary primary"}
          onClick={(event) => {
            event.stopPropagation();
            explain(code);
          }}
        >
          Explain with AI
        </button>
        <span className="dtc-explain-note">
          {`What it means on ${car ? `your ${car}` : "your car"}, what usually causes it, and what to check first.` +
            (provider.ready ? ` Uses ${provider.name}.` : "")}
        </span>
      </div>
    </div>
  );
}

function Section({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className="dtc-section">
      <div className="dtc-section-title">{title}</div>
      {children}
    </section>
  );
}

// `writing` is true while the explanation is still streaming in: later
// fields may be missing or cut off mid-word, so each one is shown only once
// there is something of it.
function ExplanationView({ dtc, shown, writing = false }: { dtc: Dtc; shown: ShownExplanation; writing?: boolean }) {
  const e: Explanation = shown.explanation;
  // The severity is one word; wait for all of it.
  const severity = SEVERITY[e.severity ?? ""];
  const causes = (e.likely_causes || []).filter((c) => c && c.cause);
  const checks = (e.checks || []).filter((check) => typeof check === "string" && check);
  const car = carName();

  const by = shown.source === "agent" ? `Explained by ${shown.by || "your agent"} over MCP` : `Explained by ${shown.by || "AI"}`;

  return (
    <div className="dtc-answer">
      <Section title="WHAT IT MEANS">
        <p>{e.summary}</p>
      </Section>

      {(severity || e.drive_advice) && (
        <Section title="SAFE TO DRIVE?">
          <p>
            {severity && <span className={`dtc-severity sev-${e.severity}`}>{severity}</span>}
            {e.drive_advice && ` ${e.drive_advice}`}
          </p>
        </Section>
      )}

      {causes.length > 0 && (
        <Section title="LIKELY CAUSES">
          <ol className="dtc-list-numbered">
            {causes.map((c, index) => {
              const name = c.cause!.trim();
              // While the cause itself is being written, don't end it for the AI.
              const cause = /[.!?:]$/.test(name) || c.detail === undefined ? name : `${name}.`;
              return (
                <li key={index}>
                  <span className="dtc-cause">{cause}</span> <span>{c.detail || ""}</span>
                </li>
              );
            })}
          </ol>
        </Section>
      )}

      {checks.length > 0 && (
        <Section title="CHECK FIRST">
          <ol className="dtc-list-numbered">
            {checks.map((check, index) => (
              <li key={index}>{check}</li>
            ))}
          </ol>
        </Section>
      )}

      {e.vehicle_notes && e.vehicle_notes.trim() && (
        <Section title={car ? `ON THE ${car.toUpperCase()}` : "ON THIS CAR"}>
          <p>{e.vehicle_notes}</p>
        </Section>
      )}

      {e.confidence === "low" && (
        <p className="dtc-caution">The AI is not confident about this code on your car. Do not buy parts based on this answer.</p>
      )}

      {writing ? (
        <div className="dtc-answer-foot writing">
          <span>{`${currentProvider().name} is writing…`}</span>
          <div className="dtc-progress"></div>
        </div>
      ) : (
        <div className="dtc-answer-foot">
          <span>{`${by}${car ? ` for your ${car}` : ""}. AI makes mistakes. Verify before you buy parts.`}</span>
          <button
            className="dtc-small-btn"
            onClick={(event) => {
              event.stopPropagation();
              explain(dtc.name, true);
            }}
          >
            Explain again
          </button>
        </div>
      )}
    </div>
  );
}

// --------------------------------------------------------- setup popup

/** The app's dropdown, listing the AI services. */
export function ProviderDropdown({ menuKey }: { menuKey: string }) {
  const providers = useStore(dtcs, (s) => s.providers);
  useStore(dtcs, (s) => s.chosenProvider);
  return (
    <Dropdown
      menuKey={menuKey}
      className="dropdown ai-dropdown"
      text={providerLabel(currentProvider())}
      items={providers.map((p) => ({ value: p.id, label: providerLabel(p) }))}
      onSelect={chooseProvider}
      stopMenuClicks
    />
  );
}

// The setup as a popup over the screen, with everything behind it dimmed.
// Clicking the dimmed area, CANCEL or Escape closes it.
function SetupPopup({ code }: { code: string }) {
  const dtc = useStore(dtcs, (s) => s.codes.find((c) => c.name === code));
  // Fade in when it opens, not every time it is redrawn.
  const [opening] = useState(true);

  useEffect(() => {
    const onKey = (event: globalThis.KeyboardEvent) => {
      if (event.key === "Escape") closeSetup();
    };
    document.addEventListener("keydown", onKey);
    return () => document.removeEventListener("keydown", onKey);
  }, []);

  return (
    <div
      className={opening ? "dtc-modal-backdrop opening" : "dtc-modal-backdrop"}
      onMouseDown={(event) => {
        if (event.target === event.currentTarget) closeSetup();
      }}
    >
      <div className="dtc-modal" role="dialog" aria-modal="true" aria-label={`Explain ${code}`}>
        <div className="dtc-modal-head">
          <div className="dtc-modal-title">{`EXPLAIN ${code}`}</div>
          {dtc && hasDescription(dtc) && <div className="dtc-modal-sub">{dtc.description}</div>}
        </div>
        <KeySetup code={code} />
      </div>
    </div>
  );
}

// Shown in the popup when the chosen AI service isn't ready yet: pick one, and
// paste a key (APIs), sign in (an installed app that is signed out) or
// confirm the app is installed. Laid out like the PID List's custom PID
// form: labelled fields, then a footer with the buttons on the right.
function KeySetup({ code }: { code: string }) {
  useStore(dtcs, (s) => s.providers);
  useStore(dtcs, (s) => s.chosenProvider);
  const signingIn = useStore(dtcs, (s) => s.signingIn);
  const error = useStore(dtcs, (s) => s.errors.get(code));
  const [key, setKey] = useState("");
  const input = useRef<HTMLInputElement>(null);
  const provider = currentProvider();

  useEffect(() => {
    if (provider.kind === "api") input.current?.focus();
  }, [provider.id, provider.kind]);

  const saveKey = () => {
    const trimmed = key.trim();
    if (!trimmed) {
      input.current?.focus();
      return;
    }
    saveKeyAndExplain(code, trimmed);
  };

  let text: string;
  const actions: ReactNode[] = [];
  if (provider.kind === "api") {
    text = `One-time setup. Each explanation costs a few cents, billed to your ${provider.name} account. Your key is stored in your system keychain.`;
    // Opens the key page in the user's browser, not the app window.
    actions.push(
      <button key="get" className="btn" onClick={() => openInBrowser(provider.keyUrl)}>
        Get a key
      </button>,
      <button key="save" className="btn primary" onClick={saveKey}>
        Save and explain
      </button>,
    );
  } else if (provider.needsSignIn) {
    // Installed but signed out: one click opens the app's own sign-in page
    // in the browser, and the code is explained as soon as that's done.
    if (signingIn === provider.id) {
      text = `Finish signing in to ${provider.name} in your browser. The explanation for ${code} starts when you are done.`;
    } else {
      text = `${provider.name} is installed but not signed in. Sign in once, in your browser.`;
      actions.push(
        <button key="signin" className="btn primary" onClick={() => signInAndExplain(code)}>
          Sign in and explain
        </button>,
      );
    }
  } else if (provider.ready) {
    text = `${provider.name} is installed. No setup needed. It runs in an empty folder and can't see your files.`;
    actions.push(
      <button key="explain" className="btn primary" onClick={() => explain(code)}>
        Explain
      </button>,
    );
  } else {
    text = `${provider.name} is not installed on this computer. Install it, sign in, then check again.`;
    actions.push(
      <button key="check" className="btn primary" onClick={() => emit("get-ai-status")}>
        Check again
      </button>,
    );
  }

  // "Not signed in" is already what this box says.
  const showError = error && !(provider.needsSignIn && error === NOT_SIGNED_IN);

  return (
    <div className="dtc-key-setup">
      <div className="dtc-key-fields">
        <div className="dtc-key-field">
          <span className="dtc-key-label">AI SERVICE</span>
          <ProviderDropdown menuKey="dtc-setup-provider" />
        </div>
        {provider.kind === "api" && (
          <div className="dtc-key-field grow">
            <span className="dtc-key-label">API KEY</span>
            <input
              ref={input}
              className="ai-key-input"
              type="password"
              placeholder={`Paste your ${provider.name} API key`}
              autoComplete="off"
              spellCheck={false}
              value={key}
              onChange={(event) => setKey(event.target.value)}
              onKeyDown={(event) => {
                if (event.key === "Enter") saveKey();
              }}
            />
          </div>
        )}
      </div>
      <p className="dtc-key-text">{text}</p>
      {signingIn === provider.id && <div className="dtc-progress"></div>}
      <div className="dtc-key-footer">
        <div className="dtc-key-hint">{showError ? error : ""}</div>
        <button className="btn" onClick={closeSetup}>
          Cancel
        </button>
        {actions}
      </div>
    </div>
  );
}
