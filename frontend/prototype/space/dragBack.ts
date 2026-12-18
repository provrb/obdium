// Dragging a graph sideways to look at an earlier moment.

import { useRef, type PointerEvent } from "react";
import { historyEnd, isRecorded, lookAt, now } from "./telemetry";

/** What a graph's element needs. `span` is how much time its width shows, in
 *  milliseconds. Off: the graph can't be dragged now. */
export function useDragBack(span: number, on: boolean) {
  const grab = useRef<{ x: number; at: number; width: number } | null>(null);
  return {
    title: on ? "Drag to look back" : undefined,
    onPointerDown(event: PointerEvent<HTMLElement>) {
      const width = event.currentTarget.clientWidth;
      if (!on || event.button !== 0 || width < 1) return;
      grab.current = { x: event.clientX, at: now(), width };
      event.currentTarget.setPointerCapture(event.pointerId);
    },
    onPointerMove(event: PointerEvent<HTMLElement>) {
      if (!grab.current) return;
      const { x, at, width } = grab.current;
      if (event.clientX === x && now() === at) return;
      const t = at - ((event.clientX - x) / width) * span;
      // Dragged past the newest: live again.
      lookAt(t >= historyEnd() && !isRecorded() ? null : t);
    },
    onLostPointerCapture() {
      grab.current = null;
    },
  };
}
