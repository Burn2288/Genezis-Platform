import { useId, useState } from "react";

type Point = { date: string; value: number; secondary?: number };

/** Presentation only. The caller owns period, unit and authoritative totals. */
export function R6Trend({ points, label, compact = false }: {
  points: readonly Point[];
  label: string;
  compact?: boolean;
}) {
  const id = useId().replace(/:/g, "");
  const [choice, choose] = useState<string>();
  if (points.length < 2 || points.some(p => !p.date || !Number.isFinite(p.value))) return null;
  const index = points.findIndex(p => p.date === choice);
  const current = index < 0 ? points.length - 1 : index;
  const hasBoth = points.every(p => Number.isFinite(p.secondary));
  const lines = [points.map(p => p.value)];
  if (hasBoth) lines.push(points.map(p => p.secondary!));
  const min = Math.min(...lines.flat()), max = Math.max(...lines.flat());
  const low = min < 0 ? min : Math.max(0, min - (max - min) * .2);
  const high = Math.max(max, 0);
  const y = (n: number) => high === low ? 40 : 72 - 64 * (n - low) / (high - low);
  const x = (i: number) => 10 + i * 280 / (points.length - 1);
  const describe = (p: Point) => [p.date, p.value, ...(hasBoth ? [p.secondary] : [])].join(" · ");
  return <div className="r6-trend" data-compact={compact}>
    <output>{describe(points[current])}</output>
    <svg aria-hidden="true" viewBox="0 0 300 80" preserveAspectRatio="none">
      <defs><linearGradient id={id} x2="0" y2="1">
        <stop stopColor="currentColor" stopOpacity=".27" />
        <stop offset="1" stopColor="currentColor" stopOpacity="0" />
      </linearGradient></defs>
      {[8,40,72].map(n => <path key={n} d={`M10 ${n}h280`} stroke="currentColor" strokeOpacity=".15" strokeDasharray="3 4" />)}
      {low < 0 && <path d={`M10 ${y(0)}h280`} stroke="currentColor" opacity=".6" />}
      <path d={`M${x(current)} 5v70`} stroke="currentColor" opacity=".45" />
      {lines.map((line, j) => {
        const d = line.map((v,i) => (i ? "L" : "M") + x(i) + " " + y(v)).join(" ");
        const color = j ? "#ffab8d" : "currentColor";
        return <g key={j}>
          {!j && min >= 0 && <path d={d + "V80H10Z"} fill={`url(#${id})`} />}
          <path d={d} stroke={color} strokeWidth="2.3" fill="none" vectorEffect="non-scaling-stroke" strokeLinejoin="round"/>
          {line.map((v,i) => <circle key={i} cx={x(i)} cy={y(v)} r={current===i?4:2} fill={color}/>)}
        </g>;
      })}
    </svg>
    <input type="range" min={0} max={points.length-1} step={1} value={current}
      aria-label={label} aria-valuetext={describe(points[current])}
      onChange={e => choose(points[Number(e.currentTarget.value)].date)} />
    <div><span>{points[0].date}</span><span>{points[points.length-1].date}</span></div>
  </div>;
}
