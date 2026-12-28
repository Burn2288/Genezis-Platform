export type Bounds = { from_secs: number; until_secs: number };
export type StatsPeriod = number | Bounds;
export type Metric = "active_users" | "new_users" | "known_members";
type Bucket = Bounds & Record<Metric, number | null>;
export type StatsReply = Partial<Bounds> & {
  period_days?: number | null;
  series?: Bucket[];
  activity_since?: number | null;
  members_since?: number | null;
  new_since?: number | null;
};

export function statsParams(days: StatsPeriod) {
  return typeof days === "number" ? {period_days:days} : days;
}
export function matchesPeriod(reply: StatsReply | undefined, days: StatsPeriod) {
  return typeof days === "number" ? reply?.period_days === days :
    reply?.from_secs === days.from_secs && reply.until_secs === days.until_secs;
}
export const utc = (n: number) => new Date(n*1000).toISOString().slice(0,16);
export function periodLabel(days: StatsPeriod, ru: boolean) {
  if (typeof days === "number") return days === 1 ? (ru ? "24 часа" : "24 hours")
    : days + (ru ? " дней" : " days");
  return [days.from_secs,days.until_secs].map(n => utc(n).replace("T"," ")).join(" – ")+" UTC";
}


export function validSeries(data: StatsReply | undefined) {
  if (!data) return [];
  const {series,from_secs:lo,until_secs:hi}=data;
  if (!Array.isArray(series) || !series.length || series.length>366 ||
    typeof lo!=="number" || typeof hi!=="number" || !Number.isSafeInteger(lo) ||
    !Number.isSafeInteger(hi) || lo<0 || hi<=lo || hi>=253402300800) return [];
  let at=lo;
  for (const b of series) {
    if (!b || b.from_secs!==at || !Number.isSafeInteger(b.until_secs) ||
        b.until_secs<=at || b.until_secs>hi) return [];
    at=b.until_secs;
  }
  return at===hi ? series : [];
}

type PeriodCounts = StatsReply & {
  active_users?: number | null;
  new_users?: number | null;
  verified_users: number;
};

export function overviewPeriod(counts: PeriodCounts | undefined, days: StatsPeriod) {
  function count(value?: number | null) {
    return counts && matchesPeriod(counts,days) && typeof value === "number" &&
      Number.isSafeInteger(value) && value >= 0 && value <= counts.verified_users
      ? value : null;
  }
  return {
    active: count(counts?.active_users),
    newUsers: count(counts?.new_users),
    buckets: matchesPeriod(counts,days) ? validSeries(counts) : [],
  };
}
