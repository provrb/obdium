// Checks types.ts against the JSON schemas Rust writes (schema.json). Each
// map below must list every field of its type, marked required or optional
// as the TypeScript type has it: the compiler checks the map against the
// type, and this test checks the map against Rust's schema.

import { describe, expect, it } from "vitest";
import schema from "./schema.json";
import type {
  Accent,
  IndexEntry,
  IndexRect,
  Issue,
  Layout,
  LayoutItem,
  LibraryIndex,
  Meta,
  Report,
  SpaceDocument,
  TemplateRef,
  TrashEntry,
  WidgetDoc,
} from "./types";

type Fields<T> = { [K in keyof T]-?: undefined extends T[K] ? "optional" : "required" };

interface JsonSchema {
  properties?: Record<string, unknown>;
  required?: string[];
  enum?: string[];
  oneOf?: { const?: string; enum?: string[] }[];
  $defs?: Record<string, JsonSchema>;
}

function check(name: string, def: JsonSchema | undefined, fields: Record<string, "required" | "optional">) {
  expect(def, `${name} is missing from schema.json`).toBeDefined();
  expect(Object.keys(fields).sort(), `${name}: fields differ from Rust`).toEqual(Object.keys(def!.properties ?? {}).sort());
  const required = Object.entries(fields)
    .filter(([, r]) => r === "required")
    .map(([k]) => k)
    .sort();
  expect(required, `${name}: required fields differ from Rust`).toEqual((def!.required ?? []).slice().sort());
}

const doc = schema.SpaceDocument as JsonSchema;
const index = schema.LibraryIndex as JsonSchema;
const report = schema.Report as JsonSchema;

describe("Space types match Rust's schema", () => {
  it("SpaceDocument and its parts", () => {
    check("SpaceDocument", doc, {
      format: "required",
      formatVersion: "required",
      id: "required",
      revision: "optional",
      meta: "required",
      layout: "required",
      widgets: "required",
    } satisfies Fields<SpaceDocument>);
    check("Meta", doc.$defs?.Meta, {
      name: "required",
      description: "optional",
      icon: "optional",
      accent: "optional",
      author: "optional",
      license: "optional",
      createdAt: "required",
      updatedAt: "required",
      template: "optional",
    } satisfies Fields<Meta>);
    check("TemplateRef", doc.$defs?.TemplateRef, { id: "required", version: "required" } satisfies Fields<TemplateRef>);
    check("Layout", doc.$defs?.Layout, { columns: "required", items: "required" } satisfies Fields<Layout>);
    check("LayoutItem", doc.$defs?.LayoutItem, {
      i: "required",
      x: "required",
      y: "required",
      w: "required",
      h: "required",
    } satisfies Fields<LayoutItem>);
    check("WidgetDoc", doc.$defs?.WidgetDoc, {
      kind: "required",
      version: "required",
      bindings: "optional",
      config: "optional",
    } satisfies Fields<WidgetDoc>);
  });

  it("accents", () => {
    const accent = doc.$defs?.Accent;
    const values = accent?.enum ?? accent?.oneOf?.flatMap((o) => o.enum ?? (o.const ? [o.const] : [])) ?? [];
    const ours: Record<Accent, true> = { grey: true, blue: true, green: true, amber: true, red: true, violet: true, teal: true, pink: true };
    expect(Object.keys(ours).sort()).toEqual(values.slice().sort());
  });

  it("the library index", () => {
    check("LibraryIndex", index, { version: "required", spaces: "required", trash: "optional" } satisfies Fields<LibraryIndex>);
    check("IndexEntry", index.$defs?.IndexEntry, {
      id: "required",
      name: "required",
      accent: "required",
      icon: "optional",
      revision: "required",
      updatedAt: "required",
      widgetCount: "required",
      layout: "required",
      readOnly: "optional",
      pinned: "optional",
      openedAt: "optional",
    } satisfies Fields<IndexEntry>);
    check("IndexRect", index.$defs?.IndexRect, { x: "required", y: "required", w: "required", h: "required", kind: "required" } satisfies Fields<IndexRect>);
    check("TrashEntry", index.$defs?.TrashEntry, { id: "required", name: "required", deletedAt: "required" } satisfies Fields<TrashEntry>);
  });

  it("validation reports", () => {
    check("Report", report, { issues: "required" } satisfies Fields<Report>);
    check("Issue", report.$defs?.Issue, { path: "required", code: "required", severity: "required", message: "required" } satisfies Fields<Issue>);
  });
});
