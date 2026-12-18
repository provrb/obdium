// Fades a scrolling box out at whichever edge has more past it. This measures
// how much is hidden; the fade itself is a mask in scrollbar.css (.fades).

/** The longest a fade gets. Less is hidden than this, and it's shorter, so
 *  it eases in and out as you scroll instead of popping. */
const LONGEST = 44;

/** A ref for the scrolling element: `<div className="fades" ref={scrollFade}>`. */
export function scrollFade(element: HTMLElement | null) {
  if (!element) return;

  let frame = 0;
  const set = (name: string, size: number) => {
    const value = `${Math.round(Math.min(LONGEST, Math.max(0, size)))}px`;
    if (element.style.getPropertyValue(name) !== value) element.style.setProperty(name, value);
  };
  const update = () => {
    frame = 0;
    const { scrollTop, scrollHeight, clientHeight, clientWidth, offsetWidth } = element;
    const borders = getComputedStyle(element);
    set("--fade-top", scrollTop);
    // A pixel of slack: scrollTop can stop at a fraction short of the end.
    set("--fade-bottom", scrollHeight - clientHeight - scrollTop - 1);
    // The scrollbar stays solid.
    set("--fade-bar", offsetWidth - clientWidth - parseFloat(borders.borderLeftWidth) - parseFloat(borders.borderRightWidth));
  };
  const soon = () => {
    if (!frame) frame = requestAnimationFrame(update);
  };

  element.addEventListener("scroll", soon, { passive: true });
  // The box resizing, or rows being added, removed or opened.
  const resized = new ResizeObserver(soon);
  resized.observe(element);
  const changed = new MutationObserver(soon);
  changed.observe(element, { childList: true, subtree: true, attributes: true, attributeFilter: ["class", "style"] });
  soon();

  return () => {
    element.removeEventListener("scroll", soon);
    resized.disconnect();
    changed.disconnect();
    cancelAnimationFrame(frame);
  };
}
