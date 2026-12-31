import { useId, useState } from "react";
import "./R81Chart.css";
import { utc, type StatsReply, type Metric } from "./R81Series";

type Props = {
  buckets: NonNullable<StatsReply["series"]>;
  data: StatsReply;
  ru: boolean;
};

type Dot = {
  x: number;
  y: number;
  value: number;
  index: number;
};

const WIDTH = 320;
const HEIGHT = 76;
const BASE = 70;
const TOP = 6;
const PAD = 5;

// Each segment stays between its endpoints. Missing days never get bridged.
function curve(segment: readonly Dot[]): string {
  const first = segment[0];
  let path = `M ${first.x} ${first.y}`;
  for (let i = 1; i < segment.length; i++) {
    const previous = segment[i - 1];
    const current = segment[i];
    const dx = (current.x - previous.x) * 0.38;
    path += ` C ${previous.x + dx} ${previous.y}, ${current.x - dx} ${current.y}, ${current.x} ${current.y}`;
  }
  return path;
}

export function R81Chart({ buckets, data, ru }: Props) {
  const uid = useId().replace(/:/g, "");
  const gradientId = `r81-active-fill-${uid}`;
  const titleId = `r81-active-title-${uid}`;
  const descriptionId = `r81-active-description-${uid}`;

  const [metric, select] = useState<Metric>("active_users");
  const [stamp, inspect] = useState<number>();
  const next = metric === "active_users" ? "new_users" :
    metric === "new_users" ? "known_members" : "active_users";
  const labels = {
    active_users: ru ? "Активные" : "Active users",
    new_users: ru ? "Новые пользователи" : "New users",
    known_members: ru ? "Участники проектов" : "Project members",
  };
  const points = buckets.map(b => b[metric]);
  const since = metric === "active_users" ? data.activity_since :
    metric === "known_members" ? data.members_since : data.new_since;
  const step = buckets.length ? buckets[0].until_secs - buckets[0].from_secs : 0;
  const period = step >= 86400 ? step/86400 + (ru ? " сут." : " d")
    : step >= 3600 ? (ru ? "1 ч" : "1 h") : "";
  const title = <button type="button" className="r81-chart__title"
    style={{width:"auto",minWidth:0,padding:0,background:"transparent",border:0,
      color:"inherit",minHeight:36,textAlign:"start"}}
    aria-label={labels[metric] + (ru ? ". Показать " : ". Show ") + labels[next]}
    onClick={()=>select(next)}>{labels[metric]} ↻</button>;
  const note = typeof since==="number" && Number.isSafeInteger(since) && since>=0 &&
    since<253402300800 && (metric==="known_members" || since>(data.from_secs??0))
    ? <small className="r6-meta">{ru?"Первая отметка — ":"First observation — "}
        {utc(since).replace("T"," ")} UTC</small> : null;
  const unavailable = ru ? "Нет данных" : "No data";

  const values = points.map(value =>
    typeof value === "number" && Number.isSafeInteger(value) && value >= 0
      ? value
      : null,
  );

  let maximum = 0;
  let available = 0;
  for (const value of values) {
    if (value === null) continue;
    available++;
    maximum = Math.max(maximum, value);
  }

  if (!available) {
    return (
      <div className="r81-chart r81-chart--empty" style={{flexWrap:"wrap"}} data-testid="r81-chart-empty">
        <span className="r81-chart__empty-title">{title}</span>
        <span className="r81-chart__empty-status">{ru ? "Нет истории" : "No history"}</span>
        {note}
      </div>
    );
  }

  const segments: Dot[][] = [];
  let current: Dot[] = [];
  const scale = Math.max(1, maximum);
  const format = new Intl.NumberFormat(ru ? "ru-RU" : "en-GB");

  for (let index = 0; index < values.length; index++) {
    const value = values[index];
    if (value === null) {
      if (current.length) segments.push(current);
      current = [];
      continue;
    }
    current.push({
      index,
      value,
      x: values.length === 1
        ? WIDTH / 2
        : PAD + index * (WIDTH - PAD * 2) / (values.length - 1),
      y: BASE - (value / scale) * (BASE - TOP),
    });
  }
  if (current.length) segments.push(current);

  const picked = buckets.findIndex(b => b.from_secs === stamp);
  const index = picked < 0 ? buckets.length - 1 : picked;
  const bucket = buckets[index];
  const at = (i: number) => inspect(buckets[Math.max(0, Math.min(i, buckets.length-1))].from_secs);
  const description = values.map((value, index) => {
    const day = utc(buckets[index].from_secs)+" – "+utc(buckets[index].until_secs)+" UTC";
    return `${day} — ${value === null ? unavailable : format.format(value)}`;
  }).join("; ");

  return (
    <figure className="r81-chart" data-testid="r81-chart">
      <figcaption className="r81-chart__heading" id={titleId}>
        <span className="r81-chart__title">{title}</span>
        {period && <span className="r81-chart__period">{period}</span>}
      </figcaption>
      <svg
        className="r81-chart__plot"
        onClick={e=>{
          const rect = e.currentTarget.getBoundingClientRect();
          if (rect.width) at(Math.round(((e.clientX-rect.left)*WIDTH/rect.width-PAD)*(values.length-1)/(WIDTH-2*PAD)));
        }}
        viewBox={`0 0 ${WIDTH} ${HEIGHT}`}
        preserveAspectRatio="none"
        role="img"
        aria-labelledby={titleId}
        aria-describedby={descriptionId}
        focusable="false"
      >
        <desc id={descriptionId}>{description}</desc>
        <defs>
          <linearGradient
            id={gradientId}
            gradientUnits="userSpaceOnUse"
            x1="0" x2="0" y1={TOP} y2={BASE}
          >
            <stop offset="0%" stopColor="currentColor" stopOpacity="0.25" />
            <stop offset="65%" stopColor="currentColor" stopOpacity="0.09" />
            <stop offset="100%" stopColor="currentColor" stopOpacity="0.015" />
          </linearGradient>
        </defs>

        <line
          className="r81-chart__baseline"
          x1={PAD} x2={WIDTH - PAD}
          y1={BASE} y2={BASE}
          vectorEffect="non-scaling-stroke"
        />

        {segments.map(segment => {
          const first = segment[0];
          const last = segment[segment.length - 1];
          if (segment.length === 1) {
            return (
              <circle
                key={first.index}
                cx={first.x}
                cy={first.y}
                r={3}
                fill="currentColor"
                className="r81-chart__point"
              >
                <title>{format.format(first.value)}</title>
              </circle>
            );
          }

          const path = curve(segment);
          return (
            <g key={first.index}>
              <path
                d={`${path} L ${last.x} ${BASE} L ${first.x} ${BASE} Z`}
                fill={`url(#${gradientId})`}
                stroke="none"
              />
              <path
                d={path}
                fill="none"
                stroke="currentColor"
                strokeWidth={1.8}
                strokeLinecap="round"
                strokeLinejoin="round"
                vectorEffect="non-scaling-stroke"
              />
              {last.index === values.length - 1 && (
                <circle
                  cx={last.x}
                  cy={last.y}
                  r={2.6}
                  fill="currentColor"
                  className="r81-chart__point"
                >
                  <title>{format.format(last.value)}</title>
                </circle>
              )}
            </g>
          );
        })}
        <line x1={values.length===1?WIDTH/2:PAD+index*(WIDTH-2*PAD)/(values.length-1)}
          x2={values.length===1?WIDTH/2:PAD+index*(WIDTH-2*PAD)/(values.length-1)}
          y1={TOP} y2={BASE} stroke="currentColor" strokeDasharray="2 3" />
      </svg>
      <div className="r85-point">
        <button type="button" disabled={!index} aria-label={ru?"Предыдущий интервал":"Previous interval"} onClick={()=>at(index-1)}>‹</button>
        <output aria-live="polite">{utc(bucket.from_secs).replace("T"," ")} – {utc(bucket.until_secs).replace("T"," ")} UTC
          <strong>{values[index] === null ? unavailable : format.format(values[index]!)}</strong></output>
        <button type="button" disabled={index===values.length-1} aria-label={ru?"Следующий интервал":"Next interval"} onClick={()=>at(index+1)}>›</button>
      </div>
      {(note || metric==="active_users") && <details><summary>{ru ? "О данных" : "About this data"}</summary>
      {metric==="active_users" && <small className="r6-meta">{ru
        ? "По началу и последней активности сохранённых сеансов."
        : "From retained session starts and latest activity."}</small>}
      {note}
      </details>}
    </figure>
  );
}
