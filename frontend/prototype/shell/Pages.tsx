// The Spaces area: the library, the welcome page and the open Space. Spaces
// have their own look (Inter, sentence case, outlined cards with a preview
// of each Space's layout). Their button is now the app's button everywhere
// (shell.css, "buttons").

import { Plus, Trash2 } from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { scrollFade } from "../../src/lib/scrollFade";
import { Select } from "../../src/components/Select";
import { useStore } from "../../src/lib/store";
import { Screen } from "../../src/screens/Screen";
import { reportMatches, useSearchQuery } from "../../src/state/ui";
import {
  ACCENTS,
  library,
  relativeTime,
  TEMPLATES,
  widgetCount,
  type SpaceEntry,
  type Template,
} from "./library";
import { ImportSpace } from "./Transfer";
import { LayoutPreview } from "./LayoutPreview";
import { renameSpace } from "../space/document";
import { createAndOpen, openPage, openSpace } from "./nav";
import { RenameField, SpaceMenu } from "./SpaceMenu";

const create = (templateId?: string) => void createAndOpen(templateId);

function SpaceName({ space, renaming, setRenaming }: { space: SpaceEntry; renaming: boolean; setRenaming: (on: boolean) => void }) {
  if (!renaming) return <b>{space.name}</b>;
  return (
    <RenameField
      name={space.name}
      onDone={(name) => {
        setRenaming(false);
        if (name !== null) renameSpace(space.id, name);
      }}
    />
  );
}

/** A Space as a card: its layout, then name and one line of details, as on
 *  Vercel's project cards. The whole card opens it; "⋯" holds the rest. */
function SpaceCard({ space, large = false }: { space: SpaceEntry; large?: boolean }) {
  const [renaming, setRenaming] = useState(false);
  const detail = space.pinned
    ? `Pinned · ${relativeTime(space.updatedAt)}`
    : `${relativeTime(space.updatedAt)} · ${widgetCount(space.layout)}`;
  return (
    <div className={"sp-card" + (large ? " large" : "")}>
      <button className="sp-card-hit" title={space.name + " · " + widgetCount(space.layout)} aria-label={`Open ${space.name}`} onClick={() => openSpace(space.id)} />
      <div className="sp-card-preview">
        <LayoutPreview layout={space.layout} accent={ACCENTS[space.accent]} rows={large ? 7 : 6} />
      </div>
      <div className="sp-card-foot">
        <div className="sp-card-text">
          {large && <span className="sp-eyebrow">{space.openedAt ? "Last opened" : "Recently added"}</span>}
          <SpaceName space={space} renaming={renaming} setRenaming={setRenaming} />
          <span>{large ? `Edited ${relativeTime(space.updatedAt)} · ${widgetCount(space.layout)}` : detail}</span>
        </div>
        {!renaming && <SpaceMenu space={space} onRename={() => setRenaming(true)} />}
      </div>
    </div>
  );
}

/** A template: makes a new Space from it, or with `onPick`, does what the
 *  caller wants with it (an empty Space fills itself from one). */
export function TemplateCard({ template, onPick }: { template: Template; onPick?: (template: Template) => void }) {
  const accent = ACCENTS[template.accent];
  return (
    <button title={template.description} className="sp-card template" onClick={() => (onPick ? onPick(template) : create(template.id))}>
      <div className="sp-card-preview">
        {template.id === "blank" ? (
          <div className="sp-blank">
            <Plus size={18} />
          </div>
        ) : (
          <LayoutPreview layout={template.layout} accent={accent} rows={6} />
        )}
      </div>
      <div className="sp-card-foot">
        <div className="sp-card-text">
          <b>{template.name}</b>
          <span>{template.description}</span>
        </div>
      </div>
    </button>
  );
}

function Templates() {
  return (
    <div className="sp-grid">
      {TEMPLATES.map((template) => (
        <TemplateCard key={template.id} template={template} />
      ))}
    </div>
  );
}

function SpaceListRow({ space }: { space: SpaceEntry }) {
  const [renaming, setRenaming] = useState(false);
  return (
    <div className="sp-row">
      <button className="sp-card-hit" aria-label={`Open ${space.name}`} onClick={() => openSpace(space.id)} />
      <span className="alt-thumbnail"><LayoutPreview layout={space.layout} accent={ACCENTS[space.accent]} /></span>
      <span className="sp-row-name">
        <SpaceName space={space} renaming={renaming} setRenaming={setRenaming} />
      </span>
      {space.pinned && <span className="sp-row-meta">Pinned</span>}
      <span className="sp-row-meta">{widgetCount(space.layout)}</span>
      <span className="sp-row-meta wide">Edited {relativeTime(space.updatedAt)}</span>
      {!renaming && <SpaceMenu space={space} onRename={() => setRenaming(true)} />}
    </div>
  );
}

function SpaceRows({ spaces }: { spaces: SpaceEntry[] }) {
  const [limit, setLimit] = useState(100);
  return (
    <div className="sp-rows">
      {spaces.slice(0, limit).map((space) => (
        <SpaceListRow key={space.id} space={space} />
      ))}
      {spaces.length > limit && <button className="btn" onClick={() => setLimit(limit + 100)}>Show more ({spaces.length - limit} remaining)</button>}
    </div>
  );
}

/** Opens the trash, once there is something in it. */
function TrashButton() {
  const count = useStore(library, (s) => s.trash.length);
  if (count === 0) return null;
  return (
    <button className="btn" title={`${count} deleted ${count === 1 ? "Space" : "Spaces"}`} onClick={() => openPage("trash")}>
      <Trash2 size={14} />
      Trash
    </button>
  );
}

/** No Spaces yet: say what a Space is, one button, then the templates. */
function Welcome() {
  return (
    <>
      <div className="sp-welcome caps">
        <h1>Spaces</h1>
        <p>A page with only the readings, graphs and codes you choose.</p>
        <div className="sp-actions">
          <button className="btn primary" onClick={() => create()}>
            <Plus size={15} />
            New Space
          </button>
          <ImportSpace />
          <TrashButton />
        </div>
      </div>
      <h2>Or start from a template</h2>
      <Templates />
    </>
  );
}

export function LibraryPage() {
  const spaces = useStore(library, (s) => s.spaces);
  // The same top-right search as every other screen (upper case, from ui.ts).
  const q = useSearchQuery("library");

  const [order, setOrder] = useState("recent");
  const [templates, setTemplates] = useState(false);
  const sorted = useMemo(() => spaces.slice().sort((a, b) => order === "name" ? a.name.localeCompare(b.name)
    : order === "edited" ? b.updatedAt - a.updatedAt : b.openedAt - a.openedAt), [spaces, order]);
  const shown = useMemo(() => (q ? sorted.filter((space) => space.name.toUpperCase().includes(q)) : sorted), [sorted, q]);
  useEffect(() => reportMatches("library", shown.length), [shown.length, q]);
  const pinned = sorted.filter((space) => space.pinned);
  const asList = spaces.length > 40;
  const pinnedRest = pinned.filter(space => space !== sorted[0]);
  const remaining = sorted.slice(1).filter(space => asList || !space.pinned);

  if (spaces.length === 0) {
    return (
      <Screen id="library">
        <div className="sp-page">
          <div className="sp-body fades" ref={scrollFade}>
            <Welcome />
          </div>
        </div>
      </Screen>
    );
  }

  let body;
  if (templates && !q) {
    body = <Templates />;
  } else if (q || order !== "recent") {
    body =
      shown.length === 0 ? (
        <div className="sp-note">Nothing matches that.</div>
      ) : asList ? (
        <SpaceRows spaces={shown} />
      ) : (
        <div className="sp-grid">
          {shown.map((space) => (
            <SpaceCard key={space.id} space={space} />
          ))}
        </div>
      );
  } else if (spaces.length <= 3) {
    // A few Spaces: continue the last one, or start another. No "All" list
    // repeating the same few.
    body = (
      <>
        <div className="sp-grid">
          <SpaceCard space={sorted[0]} large />
          {sorted.slice(1).map((space) => (
            <SpaceCard key={space.id} space={space} />
          ))}
        </div>
        <h2>Start from a template</h2>
        <Templates />
      </>
    );
  } else {
    body = (
      <>
        <div className="sp-grid">
          <SpaceCard space={sorted[0]} large />
        </div>
        {pinnedRest.length > 0 && !asList && (
          <>
            <h2>Pinned</h2>
            <div className="sp-grid">
              {pinnedRest.map((space) => (
                <SpaceCard key={space.id} space={space} />
              ))}
            </div>
          </>
        )}
        {remaining.length > 0 && <h2>Other Spaces</h2>}
        {asList ? (
          <SpaceRows spaces={remaining} />
        ) : (
          <div className="sp-grid">
            {remaining.map((space) => (
              <SpaceCard key={space.id} space={space} />
            ))}
          </div>
        )}
      </>
    );
  }

  return (
    <Screen id="library">
      <div className="sp-page">
        <div className="sp-head caps">
          <div>
            <h1>Spaces</h1>
            <p>
              {spaces.length} {spaces.length === 1 ? "Space" : "Spaces"}
              {pinned.length > 0 && ` · ${pinned.length} pinned`}
            </p>
          </div>
        </div>
        {/* Buttons under the title, as on every other screen. */}
        <div className="sp-toolbar">
          <button className="btn primary" onClick={() => create()}>
            <Plus size={15} />
            New Space
          </button>
          <ImportSpace />
          <button className="btn" disabled={!!q} aria-pressed={templates} onClick={() => setTemplates(!templates)}>{templates ? "My Spaces" : "Templates"}</button>
          <TrashButton />
          {(!templates || q) && <Select className="alt-sort" label="Sort Spaces" value={order} onChange={setOrder} options={[{ value: "recent", label: "Last opened" }, { value: "edited", label: "Last edited" }, { value: "name", label: "Name" }]} />}
        </div>
        {/* Title and buttons stay put; only this scrolls, as on the other screens. */}
        <div className="sp-body fades" ref={scrollFade}>{body}</div>
      </div>
    </Screen>
  );
}

// The open Space lives in ../space/SpaceView.tsx.
export { SpaceView as SpacePage } from "../space/SpaceView";
