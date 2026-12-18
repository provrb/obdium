import { useId, useLayoutEffect, useRef, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { X } from "lucide-react";

export function Dialog({ title, children, close }: { title: string; children: ReactNode; close: () => void }) {
  const ref = useRef<HTMLDialogElement>(null);
  const id = useId();
  useLayoutEffect(() => {
    const element = ref.current!;
    element.showModal();
    return () => element.close();
  }, []);
  return createPortal(
    <dialog className="alt-dialog" ref={ref} aria-labelledby={id} onCancel={event => { event.preventDefault(); close(); }}>
      <header><h2 id={id}>{title}</h2><button className="btn icon" aria-label="Close" onClick={close}><X size={15}/></button></header>
      {children}
    </dialog>, document.body);
}
