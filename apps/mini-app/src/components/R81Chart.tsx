import { useId } from "react";
import "./R81Chart.css";

type Props = {
  points: readonly (number | null)[];
  days: number;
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

function periodLabel(days: number, ru: boolean): string {
  if (!Number.isSafeInteger(days) || days < 1) return "";
  if (!ru) return `${days} ${days === 1 ? "day" : "days"}`;
  const form = new Intl.PluralRules("ru").select(days);
  return `${days} ${form === "one" ? "день" : form === "few" ? "дня" : "дней"}`;
}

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

export function R81Chart({ points, days, ru }: Props) {
  const uid = useId().replace(/:/g, "");
  const gradientId = `r81-active-fill-${uid}`;
  const titleId = `r81-active-title-${uid}`;
  const descriptionId = `r81-active-description-${uid}`;

  const title = ru ? "Активные по дням" : "Daily active users";
  const period = periodLabel(days, ru);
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
      <div className="r81-chart r81-chart--empty" data-testid="r81-chart-empty">
        <span className="r81-chart__empty-title">{title}</span>
        <span className="r81-chart__empty-status">{ru ? "Нет истории" : "No history"}</span>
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

  const description = values.map((value, index) => {
    const day = ru ? `День ${index + 1}` : `Day ${index + 1}`;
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
      </svg>
    </figure>
  );
}
