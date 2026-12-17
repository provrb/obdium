// A Space drawn from its layout alone: each widget is a tile with a sketch
// of its kind (a number, a line, an arc). No readings, no mounts, so it is
// cheap for hundreds of cards and can never show private data.

import type { LayoutRect } from "./library";

const CELL = 10; // 12 columns -> 120 units wide
const ROW = 8;
const GAP = 1.6;

function Sketch({ r, accent }: { r: LayoutRect; accent: string }) {
  const x = r.x * CELL + GAP;
  const y = r.y * ROW + GAP;
  const w = r.w * CELL - GAP * 2;
  const h = r.h * ROW - GAP * 2;
  const pad = Math.min(3, w / 6);
  const line = (lx: number, ly: number, lw: number, opacity = 0.35) => (
    <rect x={lx} y={ly} width={lw} height={1.2} rx={0.6} fill="currentColor" opacity={opacity} />
  );

  let body;
  switch (r.kind) {
    case "value":
      body = (
        <>
          {line(x + pad, y + pad, w * 0.45)}
          <rect x={x + pad} y={y + h - pad - Math.min(5, h * 0.35)} width={w * 0.4} height={Math.min(5, h * 0.35)} rx={1} fill={accent} opacity={0.85} />
        </>
      );
      break;
    case "graph": {
      const points = Array.from({ length: 9 }, (_, i) => {
        const px = x + pad + ((w - pad * 2) * i) / 8;
        const wave = Math.sin(i * 1.3 + r.x) * 0.3 + Math.cos(i * 0.7 + r.y) * 0.2;
        const py = y + h * 0.58 + wave * (h * 0.45);
        return `${px.toFixed(1)},${py.toFixed(1)}`;
      });
      body = (
        <>
          {line(x + pad, y + pad, w * 0.3)}
          <polyline points={points.join(" ")} fill="none" stroke={accent} strokeWidth={1.1} strokeLinejoin="round" opacity={0.9} />
        </>
      );
      break;
    }
    case "gauge": {
      const cx = x + w / 2;
      const cy = y + h * 0.68;
      const rad = Math.min(w, h) * 0.36;
      const arc = (end: number) => {
        const a0 = Math.PI * 0.85;
        const a1 = a0 + (Math.PI * 1.3) * end;
        const large = a1 - a0 > Math.PI ? 1 : 0;
        return `M ${cx + rad * Math.cos(a0)} ${cy + rad * Math.sin(a0)} A ${rad} ${rad} 0 ${large} 1 ${cx + rad * Math.cos(a1)} ${cy + rad * Math.sin(a1)}`;
      };
      body = (
        <>
          <path d={arc(1)} fill="none" stroke="currentColor" strokeWidth={1.6} opacity={0.18} strokeLinecap="round" />
          <path d={arc(0.62)} fill="none" stroke={accent} strokeWidth={1.6} opacity={0.9} strokeLinecap="round" />
        </>
      );
      break;
    }
    case "status":
      body = (
        <>
          <circle cx={x + pad + 1.6} cy={y + h / 2} r={1.6} fill={accent} opacity={0.9} />
          {line(x + pad + 5, y + h / 2 - 0.6, w * 0.5, 0.45)}
        </>
      );
      break;
    case "notes":
      body = (
        <>
          {line(x + pad, y + pad, w * 0.2, 0.5)}
          {line(x + pad, y + pad + 3.4, w * 0.7, 0.25)}
          {h > 10 && line(x + pad, y + pad + 6.4, w * 0.55, 0.25)}
        </>
      );
      break;
    case "codes":
      body = (
        <>
          {[0, 1, 2, 3].filter((i) => pad + i * 5 + 3 < h).map((i) => (
            <g key={i}>
              <rect x={x + pad} y={y + pad + i * 5} width={6} height={2.2} rx={0.6} fill={i === 0 ? accent : "currentColor"} opacity={i === 0 ? 0.9 : 0.35} />
              {line(x + pad + 8, y + pad + i * 5 + 0.5, w * 0.45, 0.25)}
            </g>
          ))}
        </>
      );
      break;
  }

  return (
    <g>
      <rect x={x} y={y} width={w} height={h} rx={1.8} fill="currentColor" fillOpacity={0.045} stroke="currentColor" strokeOpacity={0.1} strokeWidth={0.5} />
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
