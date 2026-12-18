// Dragging Spaces up and down in the sidebar. The row follows the pointer
// and the rows it passes step aside; nothing is saved until it's let go.
// Alt+Up and Alt+Down move the focused Space without a mouse.
//
// Rows are the elements with data-row, top to bottom: a Space's id, or a
// "#" name for something a Space can be dragged past ("#recent", the label
// between the two groups).

import { useRef, type KeyboardEvent as ReactKeyboardEvent, type PointerEvent as ReactPointerEvent } from "react";
import { flushSync } from "react-dom";
import type { SpaceEntry } from "./library";

/** Pinned Spaces as they were dragged; ones never dragged come after. */
export function pinnedInOrder(spaces: SpaceEntry[], order: string[]) {
  const at = (space: SpaceEntry) => {
    const index = order.indexOf(space.id);
    return index < 0 ? order.length : index;
  };
  return spaces.filter((space) => space.pinned).sort((a, b) => at(a) - at(b));
}

/** Recent Spaces, most recent first, except that ones dragged into an order
 *  keep it among themselves. */
export function recentInOrder(recent: SpaceEntry[], order: string[]) {
  const placed = recent.filter((space) => order.includes(space.id)).sort((a, b) => order.indexOf(a.id) - order.indexOf(b.id));
  return recent.map((space) => (order.includes(space.id) ? placed.shift()! : space));
}

/** `rows` with the one at `from` moved to `to`. */
export function moved<T>(rows: T[], from: number, to: number) {
  const next = rows.slice();
  next.splice(to, 0, ...next.splice(from, 1));
  return next;
}

/** A Space can't go above the Recent label when nothing is pinned. */
export const firstSlot = (rows: string[]) => (rows[0] === "#recent" ? 1 : 0);

const THRESHOLD = 4;
const SETTLE = 140;
const EDGE = 28;

export function useRowDrag(drop: (rows: string[], id: string) => void) {
  const tree = useRef<HTMLDivElement>(null);
  // The latest, since a drag outlives the render it started in.
  const latest = useRef(drop);
  latest.current = drop;
  const busy = useRef(false);

  const elements = () => Array.from(tree.current?.querySelectorAll<HTMLElement>("[data-row]") ?? []);
  const names = (rows: HTMLElement[]) => rows.map((row) => row.dataset.row!);

  const onPointerDown = (down: ReactPointerEvent<HTMLElement>) => {
    const target = down.target as HTMLElement;
    const row = target.closest<HTMLElement>(".nv-space[data-row]");
    if (!row || busy.current || down.button !== 0 || target.closest(".sp-menu, input")) return;
    const root = tree.current!;
    const scroller = root.closest<HTMLElement>(".nv-scroll");

    let dragging = false;
    let rows: HTMLElement[] = [];
    let tops: number[] = [];
    let heights: number[] = [];
    let from = 0;
    let to = 0;
    let first = 0;
    let scrollStart = 0;
    let pointerY = down.clientY;
    let frame = 0;

    const begin = () => {
      rows = elements();
      from = to = rows.indexOf(row);
      if (from < 0) return false;
      first = firstSlot(names(rows));
      scrollStart = scroller?.scrollTop ?? 0;
      const boxes = rows.map((element) => element.getBoundingClientRect());
      tops = boxes.map((box) => box.top);
      heights = boxes.map((box) => box.height);
      dragging = busy.current = true;
      root.classList.add("dragging");
      row.classList.add("lifted");
      frame = requestAnimationFrame(tick);
      return true;
    };

    /** How far the row ends up from where it started, if let go now. */
    const settled = () => {
      let offset = 0;
      for (let i = from + 1; i <= to; i++) offset += tops[i] + heights[i] - (tops[i - 1] + heights[i - 1]);
      for (let i = to; i < from; i++) offset -= tops[i + 1] - tops[i];
      return offset;
    };

    const place = () => {
      const last = rows.length - 1;
      const wanted = pointerY - down.clientY + (scroller?.scrollTop ?? 0) - scrollStart;
      const offset = Math.min(tops[last] + heights[last] - tops[from] - heights[from], Math.max(tops[first] - tops[from], wanted));
      const centre = tops[from] + heights[from] / 2 + offset;
      const middle = (i: number) => tops[i] + heights[i] / 2;
      to = from;
      while (to < last && centre > middle(to + 1) - heights[from] / 2) to++;
      if (to === from) while (to > first && centre < middle(to - 1) + heights[from] / 2) to--;
      row.style.transform = `translateY(${offset}px)`;
      rows.forEach((element, i) => {
        if (i === from) return;
        const shift = i > from && i <= to ? -heights[from] : i < from && i >= to ? heights[from] : 0;
        element.style.transform = shift ? `translateY(${shift}px)` : "";
      });
    };

    // Runs while dragging, so holding the row at an edge keeps scrolling.
    const tick = () => {
      if (scroller) {
        const box = scroller.getBoundingClientRect();
        if (pointerY < box.top + EDGE) scroller.scrollTop -= 6;
        else if (pointerY > box.bottom - EDGE) scroller.scrollTop += 6;
      }
      place();
      frame = requestAnimationFrame(tick);
    };

    const onMove = (move: PointerEvent) => {
      pointerY = move.clientY;
      if (!dragging && Math.abs(pointerY - down.clientY) > THRESHOLD && !begin()) stop();
    };

    const stop = () => {
      window.removeEventListener("pointermove", onMove);
      window.removeEventListener("pointerup", onUp);
      window.removeEventListener("pointercancel", onCancel);
      window.removeEventListener("blur", onCancel);
      window.removeEventListener("keydown", onKey, true);
      cancelAnimationFrame(frame);
    };

    const finish = (commit: boolean) => {
      stop();
      if (!dragging) return;
      if (!commit) {
        to = from;
        for (const element of rows) if (element !== row) element.style.transform = "";
      }
      const result = moved(names(rows), from, to);
      const id = row.dataset.row!;
      row.classList.add("settling");
      row.style.transform = `translateY(${settled()}px)`;
      setTimeout(() => {
        root.classList.remove("dragging");
        row.classList.remove("lifted", "settling");
        for (const element of rows) element.style.transform = "";
        busy.current = false;
        // Drawn in the same frame as the transforms go, so nothing jumps.
        if (to !== from) flushSync(() => latest.current(result, id));
      }, SETTLE);
    };

    const onUp = () => {
      if (dragging) {
        place();
        // Letting go isn't a click on the row.
        const swallow = (click: MouseEvent) => {
          click.preventDefault();
          click.stopPropagation();
        };
        window.addEventListener("click", swallow, { capture: true, once: true });
        setTimeout(() => window.removeEventListener("click", swallow, true), 50);
      }
      finish(true);
    };
    const onCancel = () => finish(false);
    const onKey = (key: KeyboardEvent) => {
      if (!dragging || key.key !== "Escape") return;
      key.preventDefault();
      key.stopPropagation();
      finish(false);
    };

    window.addEventListener("pointermove", onMove);
    window.addEventListener("pointerup", onUp);
    window.addEventListener("pointercancel", onCancel);
    window.addEventListener("blur", onCancel);
    window.addEventListener("keydown", onKey, true);
  };

  const onKeyDown = (event: ReactKeyboardEvent<HTMLElement>) => {
    if (!event.altKey || (event.key !== "ArrowUp" && event.key !== "ArrowDown")) return;
    const row = (event.target as HTMLElement).closest<HTMLElement>(".nv-space[data-row]");
    if (!row || busy.current) return;
    event.preventDefault();
    event.stopPropagation();
    const rows = names(elements());
    const id = row.dataset.row!;
    const from = rows.indexOf(id);
    const to = from + (event.key === "ArrowDown" ? 1 : -1);
    if (to < firstSlot(rows) || to >= rows.length) return;
    flushSync(() => latest.current(moved(rows, from, to), id));
    tree.current?.querySelector<HTMLElement>(`[data-row="${CSS.escape(id)}"] .nv-space-open`)?.focus();
  };

  return { tree, onPointerDown, onKeyDown };
}
