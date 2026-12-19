// A count that rolls to its next value like the wheels of a combination lock.
// For counts that only go up, while the user watches them.

import { useEffect, useRef, useState } from "react";

const TAKES = 380;

export interface Wheel {
  /** What is in the window, and what comes up from below. "" is blank. */
  digit: string;
  next: string;
  /** How far it has turned to the next one, 0 to 1. */
  turn: number;
}

/** The wheels for a number on its way from one whole number to another, the
 *  leftmost first. Each turns while the one to its right goes from 9 to 0. */
export function wheels(value: number): Wheel[] {
  const places = String(Math.ceil(value)).length;
  return Array.from({ length: places }, (_, i) => {
    const size = 10 ** (places - 1 - i);
    const at = Math.floor(value / size);
    const turn = Math.max(0, (value % size) - (size - 1));
    const digit = at === 0 && size > 1 ? "" : String(at % 10);
    return { digit, next: String((at + 1) % 10), turn: size === 1 ? value - at : turn };
  });
}

export function RollingNumber({ value }: { value: number }) {
  const [shown, setShown] = useState(value);
  const now = useRef(value);

  useEffect(() => {
    const from = now.current;
    const show = (next: number) => {
      now.current = next;
      setShown(next);
    };
    if (value <= from || window.matchMedia("(prefers-reduced-motion: reduce)").matches) {
      show(value);
      return;
    }
    const start = performance.now();
    let frame = requestAnimationFrame(function step(time) {
      const part = Math.min(Math.max((time - start) / TAKES, 0), 1);
      // Quick at first, then settles.
      show(part === 1 ? value : from + (value - from) * (1 - (1 - part) ** 3));
      if (part < 1) frame = requestAnimationFrame(step);
    });
    return () => cancelAnimationFrame(frame);
  }, [value]);

  const row = wheels(shown);
  return (
    <span className="rolling">
      <span className="sr-only">{value}</span>
      {row.map(({ digit, next, turn }, i) => (
        <span className="rolling-wheel" aria-hidden="true" key={row.length - i}>
          <span style={{ transform: `translateY(${-turn * 100}%)` }}>{digit}</span>
          <span style={{ transform: `translateY(${(1 - turn) * 100}%)` }}>{next}</span>
        </span>
      ))}
    </span>
  );
}
