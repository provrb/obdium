import { useEffect, type RefObject } from "react";

const FOCUSABLE = "button:not(:disabled), input:not(:disabled), textarea:not(:disabled), [tabindex='0']";

/** For the pickers, which aren't native dialogs: Tab stays inside, Escape
 *  closes, and focus goes back to where it was. */
export function useModal(box: RefObject<HTMLElement | null>, close: () => void) {
  useEffect(() => {
    const before = document.activeElement as HTMLElement | null;
    return () => before?.isConnected ? before.focus({ preventScroll: true }) : undefined;
  }, []);
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") close();
      if (event.key !== "Tab" || !box.current) return;
      const inside = [...box.current.querySelectorAll<HTMLElement>(FOCUSABLE)].filter((el) => el.offsetParent);
      const [first, last] = [inside[0], inside[inside.length - 1]];
      const on = document.activeElement;
      if (!box.current.contains(on) || on === (event.shiftKey ? first : last)) {
        event.preventDefault();
        (event.shiftKey ? last : first)?.focus();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [box, close]);
}
