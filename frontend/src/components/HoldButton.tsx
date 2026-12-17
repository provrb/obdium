import { useEffect, useRef, type ReactNode } from "react";

interface Props {
  className: string;
  id?: string;
  title?: string;
  fillId?: string;
  onActivate: () => void;
  holdTime?: number;
  children: ReactNode;
}

/**
 * A button that acts only after being held down for `holdTime` ms, filling
 * up as it is held. Letting go early, or leaving it, cancels.
 */
export function HoldButton({ className, id, title, fillId, onActivate, holdTime = 1000, children }: Props) {
  const fill = useRef<HTMLDivElement>(null);
  const timer = useRef<number | null>(null);
  const progress = useRef(0);
  const activate = useRef(onActivate);
  activate.current = onActivate;

  const reset = () => {
    if (timer.current !== null) clearInterval(timer.current);
    timer.current = null;
    progress.current = 0;
    if (fill.current) {
      fill.current.style.transition = "width 0.3s";
      fill.current.style.width = "0%";
    }
  };

  const start = () => {
    reset();
    if (fill.current) {
      fill.current.style.transition = "none";
      fill.current.style.width = "0%";
    }
    const step = 100 / (holdTime / 10);
    timer.current = window.setInterval(() => {
      progress.current += step;
      if (fill.current) fill.current.style.width = `${Math.min(progress.current, 100)}%`;
      if (progress.current >= 100) {
        reset();
        activate.current();
      }
    }, 10);
  };

  useEffect(() => reset, []);

  return (
    <button className={className} id={id} title={title} onMouseDown={start} onMouseUp={reset} onMouseLeave={reset}>
      {children}
      <div className="btn-hold-fill" id={fillId} ref={fill}></div>
    </button>
  );
}
