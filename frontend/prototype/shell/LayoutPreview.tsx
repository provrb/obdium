// A Space drawn from its layout alone: each widget is a tile with a sketch
// of its kind (a number, a line, an arc). No readings, no mounts, so it is
// cheap for hundreds of cards and can never show private data.

import type { LayoutRect } from "./library";

const CELL = 10; // 12 columns -> 120 units wide
const ROW = 8;
const GAP = 1.6;

// Each sketch is the widget in miniature, the way a document thumbnail
// shows text as lines: a title line top left, a number where the number
// goes. Lines have square ends, like text, not rounded "pill" ends, and
// they're neutral. Colour is kept for what stands for data: a graph's line
// and a gauge's arc.
function Sketch({ r, accent }: { r: LayoutRect; accent: string }) {
  const x = r.x * CELL + GAP;
  const y = r.y * ROW + GAP;
  const w = r.w * CELL - GAP * 2;
  const h = r.h * ROW - GAP * 2;
  const pad = Math.min(3, w / 6);
  /** A line of text: `size` is its height, `opacity` how strong it reads. */
  const text = (lx: number, ly: number, lw: number, size = 1.1, opacity = 0.32) => (
    <rect x={lx} y={ly} width={Math.max(0, lw)} height={size} rx={0.2} fill="currentColor" opacity={opacity} />
  );
  const title = text(x + pad, y + pad, Math.min(w * 0.45, 22));

  let body;
  switch (r.kind) {
    case "value": {
      // A large number with its unit, then the min and max line.
      const size = Math.min(4, h * 0.26);
      const base = y + h - pad - (h > 14 ? 3 : 0);
      body = (
        <>
          {title}
          {text(x + pad, base - size, Math.min(w * 0.3, 14), size, 0.78)}
          {text(x + pad + Math.min(w * 0.3, 14) + 1, base - 1.3, 2.4, 1.1, 0.4)}
          {h > 14 && text(x + pad, y + h - pad - 1, Math.min(w * 0.42, 20), 0.9, 0.22)}
        </>
      );
      break;
    }
    case "graph": {
      const top = y + pad + 4;
      const bottom = y + h - pad - (h > 18 ? 3.5 : 1);
      const points = Array.from({ length: 13 }, (_, i) => {
        const px = x + pad + ((w - pad * 2) * i) / 12;
        const wave = Math.sin(i * 0.9 + r.x) * 0.32 + Math.cos(i * 0.45 + r.y) * 0.18;
        const py = (top + bottom) / 2 + wave * (bottom - top);
        return `${px.toFixed(1)},${py.toFixed(1)}`;
      });
      body = (
        <>
          {title}
          {[top, (top + bottom) / 2, bottom].map((gy) => (
            <line key={gy} x1={x + pad} x2={x + w - pad} y1={gy} y2={gy} stroke="currentColor" strokeOpacity={0.08} strokeWidth={0.4} />
          ))}
          <polyline points={points.join(" ")} fill="none" stroke={accent} strokeWidth={0.9} strokeLinejoin="round" opacity={0.85} />
          {h > 18 && text(x + pad, y + h - pad - 1, Math.min(w * 0.35, 24), 0.9, 0.22)}
        </>
      );
      break;
    }
    case "gauge": {
      const cx = x + w / 2;
      const rad = Math.min(w * 0.34, h * 0.48);
      const cy = y + h * 0.36 + rad * 0.75;
      const arc = (end: number) => {
        const a0 = Math.PI;
        const a1 = a0 + Math.PI * end;
        return `M ${cx + rad * Math.cos(a0)} ${cy + rad * Math.sin(a0)} A ${rad} ${rad} 0 0 1 ${cx + rad * Math.cos(a1)} ${cy + rad * Math.sin(a1)}`;
      };
      const size = Math.min(2.6, rad * 0.5);
      body = (
        <>
          {title}
          <path d={arc(1)} fill="none" stroke="currentColor" strokeWidth={1.2} opacity={0.14} />
          <path d={arc(0.58)} fill="none" stroke={accent} strokeWidth={1.2} opacity={0.85} />
          {text(cx - rad * 0.4, cy - size, rad * 0.8, size, 0.7)}
        </>
      );
      break;
    }
    case "bar": {
      const by = y + h - pad - 1.6;
      body = (
        <>
          {title}
          {h > 12 && text(x + pad, by - 5, Math.min(w * 0.3, 12), 2.6, 0.7)}
          <rect x={x + pad} y={by} width={w - pad * 2} height={1.2} fill="currentColor" opacity={0.14} />
          <rect x={x + pad} y={by} width={(w - pad * 2) * 0.58} height={1.2} fill={accent} opacity={0.85} />
        </>
      );
      break;
    }
    case "list":
    case "readiness":
      // Rows of a name and what it says on the right.
      body = (
        <>
          {title}
          {Array.from({ length: 9 }, (_, i) => i).filter((i) => pad + 5 + i * 4 + 2 < h).map((i) => (
            <g key={i}>
              {text(x + pad, y + pad + 5 + i * 4, Math.min(w * 0.38, 20), 1, 0.24)}
              {text(x + w - pad - 6, y + pad + 4.8 + i * 4, 6, 1.4, 0.55)}
            </g>
          ))}
        </>
      );
      break;
    case "tires": {
      const r = Math.min(w * 0.16, h * 0.17);
      body = (
        <>
          {title}
          {[-1, 1].flatMap((side) => [0.36, 0.75].map((at) => (
            <circle key={`${side}${at}`} cx={x + w / 2 + side * r * 1.35} cy={y + h * at} r={r} fill="none" stroke="currentColor" strokeWidth={0.9} opacity={0.3} />
          )))}
        </>
      );
      break;
    }
    case "vehicle":
      body = (
        <>
          {title}
          {text(x + pad, y + h / 2, Math.min(w * 0.6, 30), 2.2, 0.65)}
          {h > 14 && text(x + pad, y + h / 2 + 4, Math.min(w * 0.4, 20), 1, 0.24)}
        </>
      );
      break;
    case "status": {
      // One word.
      const cy = y + h - pad - 2;
      body = (
        <>
          {title}
          {text(x + pad, cy - 1, Math.min(w * 0.4, 16), 2, 0.6)}
        </>
      );
      break;
    }
    case "notes":
      body = (
        <>
          {title}
          {text(x + pad, y + pad + 4, w * 0.78, 1, 0.24)}
          {h > 10 && text(x + pad, y + pad + 6.6, w * 0.6, 1, 0.24)}
          {h > 14 && text(x + pad, y + pad + 9.2, w * 0.7, 1, 0.24)}
        </>
      );
      break;
    case "codes":
      // Rows of a code and its description, as the list shows them.
      body = (
        <>
          {title}
          {[0, 1, 2, 3, 4].filter((i) => pad + 5 + i * 4 + 2 < h).map((i) => (
            <g key={i}>
              {text(x + pad, y + pad + 5 + i * 4, 6, 1.5, 0.6)}
              {text(x + pad + 8, y + pad + 5.25 + i * 4, Math.min(w * 0.5, w - pad * 2 - 8), 1, 0.24)}
            </g>
          ))}
        </>
      );
      break;
    default:
      body = title;
  }

  return (
    <g>
      <rect x={x} y={y} width={w} height={h} rx={1.4} fill="currentColor" fillOpacity={0.04} stroke="currentColor" strokeOpacity={0.1} strokeWidth={0.4} />
      {body}
    </g>
  );
}

/** The layout at any size. */
export function LayoutPreview({ layout, accent, rows }: { layout: LayoutRect[]; accent: string; rows?: number }) {
  const height = Math.max(rows ?? 0, ...layout.map((r) => r.y + r.h), 4) * ROW;
  return (
    <svg className="sp-preview" viewBox={`0 0 120 ${height}`} preserveAspectRatio="xMidYMin meet" aria-hidden="true">
      {layout.length === 0 && (
        <rect x={GAP} y={GAP} width={120 - GAP * 2} height={height - GAP * 2} rx={2} fill="none" stroke="currentColor" strokeOpacity={0.18} strokeDasharray="2 2" strokeWidth={0.6} />
      )}
      {layout.map((r, i) => (
        <Sketch key={i} r={r} accent={accent} />
      ))}
    </svg>
  );
}
