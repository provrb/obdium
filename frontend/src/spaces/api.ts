// The Spaces library, through the backend's commands
// (backend/src/bridge/spaces.rs). Every function rejects with a
// SpacesError when the backend refuses.

import { invoke } from "../tauri";
import type { ExportReview, LibraryView, LoadedSpace, SpaceDocument, SpacesError } from "./types";

export const library = () => invoke<LibraryView>("spaces_library");

export const load = (id: string) => invoke<LoadedSpace>("spaces_load", { id });

/** Adds a Space; it gets a new id and revision 1. */
export const create = (doc: SpaceDocument) => invoke<SpaceDocument>("spaces_create", { doc });

/** Saves a change made from `baseRevision`. A conflict means the Space
 *  changed since it was opened: reload, don't retry blindly. */
export const save = (doc: SpaceDocument, baseRevision: number) => invoke<SpaceDocument>("spaces_save", { doc, baseRevision });

/** Moves a Space to the trash, where it stays 30 days. */
export const remove = (id: string) => invoke<void>("spaces_delete", { id });

export const restore = (id: string) => invoke<void>("spaces_restore", { id });

/** Deletes Spaces in the trash for good. */
export const erase = (ids: string[]) => invoke<void>("spaces_erase", { ids });

export const setPinned = (id: string, pinned: boolean) => invoke<void>("spaces_set_pinned", { id, pinned });

export const markOpened = (id: string) => invoke<void>("spaces_mark_opened", { id });

/** What an export would contain, to show before asking where to save. */
export const exportReview = (id: string) => invoke<ExportReview>("spaces_export_review", { id });

/** Asks where to save and writes the file. Resolves to its path, or null if
 *  cancelled. */
export const exportSpace = (id: string, includePrivateNotes: boolean) => invoke<string | null>("spaces_export", { id, includePrivateNotes });

/** Says which Space is being edited, so an agent leaves it alone. */
export const editing = (id: string | null) => invoke<void>("spaces_editing", { id });

/** Asks for a file and adds it as a new Space. Null if cancelled. */
export const importSpace = () => invoke<LoadedSpace | null>("spaces_import");

export function isSpacesError(error: unknown): error is SpacesError {
  return typeof error === "object" && error !== null && "code" in error && "message" in error;
}
