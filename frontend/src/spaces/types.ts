// Rust is the authority: its JSON schemas are written to schema.json beside this file, and
// types.test.ts fails when these types and the schema disagree.

export type Accent = "grey" | "blue" | "green" | "amber" | "red" | "violet" | "teal" | "pink";

export interface TemplateRef {
  id: string;
  version: number;
}

export interface Meta {
  name: string;
  description?: string | null;
  /** A name from the app's icon set, never a path or URL. */
  icon?: string | null;
  accent?: Accent;
  author?: string | null;
  license?: string | null;
  createdAt: string;
  updatedAt: string;
  template?: TemplateRef | null;
}

export interface LayoutItem {
  i: string;
  x: number;
  y: number;
  w: number;
  h: number;
}

export interface Layout {
  /** Always 12. */
  columns: number;
  items: LayoutItem[];
}

export interface WidgetDoc {
  kind: string;
  version: number;
  /** Slot name to source ids: candidates in order, or a graph's series. */
  bindings?: Record<string, string[]>;
  config?: Record<string, unknown>;
}

export interface SpaceDocument {
  format: string;
  formatVersion: number;
  id: string;
  revision?: number;
  meta: Meta;
  layout: Layout;
  widgets: Record<string, WidgetDoc>;
}

export type Severity = "error" | "warning";

export interface Issue {
  /** JSON pointer, like /widgets/w1/bindings/value/0. */
  path: string;
  code: string;
  severity: Severity;
  message: string;
}

export interface Report {
  issues: Issue[];
}

export interface IndexRect {
  x: number;
  y: number;
  w: number;
  h: number;
  kind: string;
}

export interface IndexEntry {
  id: string;
  name: string;
  accent: Accent;
  icon?: string | null;
  revision: number;
  updatedAt: string;
  widgetCount: number;
  layout: IndexRect[];
  readOnly?: boolean;
  pinned?: boolean;
  openedAt?: string | null;
}

export interface TrashEntry {
  id: string;
  name: string;
  deletedAt: string;
}

export interface LibraryIndex {
  version: number;
  spaces: IndexEntry[];
  trash?: TrashEntry[];
}

// Command answers (backend/src/bridge/spaces.rs).

export interface LibraryView {
  index: LibraryIndex;
  quarantined: { file: string; reason: string }[];
}

export interface LoadedSpace {
  doc: SpaceDocument;
  /** Made by a newer OBDium: show it, don't save it. */
  readOnly: boolean;
  migratedFrom: number | null;
  report: Report;
}

export interface ExportReview {
  privateNotes: string[];
  sharedNotes: string[];
  /** JSON pointer paths to text that looks like a VIN. */
  possibleVins: string[];
}

/** A refused command. `code` is stable; `message` is for people. */
export interface SpacesError {
  code: "io" | "invalid_id" | "not_found" | "conflict" | "read_only" | "invalid" | "unreadable" | "newer" | "unavailable";
  message: string;
  report?: Report;
  /** For a conflict: the revision now on disk. */
  current?: number;
}
