// What can be typed for a reading of your own. The backend works the value
// out (backend/src/equation.rs) and reads equations the same way.

/** Services that only read. The backend refuses the rest too. */
const READING_MODES = ["01", "02", "05", "06", "09", "1A", "21", "22"];

export const onlyReads = (mode: string) => READING_MODES.includes(mode.toUpperCase());

/** Whether it is a whole equation: every bracket closed, nothing missing.
 *  "256A" and "2(A+1)" multiply. */
export function isEquation(text: string): boolean {
  const s = text.toUpperCase().replace(/\s+/g, "");
  let i = 0;
  const value = (): boolean => {
    if (s[i] === "-") i++;
    if (s[i] === "(") {
      i++;
      if (!sum() || s[i] !== ")") return false;
      i++;
      return true;
    }
    const token = /^(\d+\.?\d*|\.\d+|[A-Z])/.exec(s.slice(i));
    if (!token) return false;
    i += token[0].length;
    return true;
  };
  const sum = (): boolean => {
    if (!value()) return false;
    while (i < s.length && s[i] !== ")") {
      if (/[+\-*/%^]/.test(s[i])) i++;
      else if (!/[A-Z0-9(]/.test(s[i])) return false;
      if (!value()) return false;
    }
    return true;
  };
  return sum() && i === s.length;
}
