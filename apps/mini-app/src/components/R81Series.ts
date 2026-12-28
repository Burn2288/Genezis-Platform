type PeriodCounts = {
  period_days?: number;
  active_users?: number | null;
  new_users?: number | null;
  verified_users: number;
};

export function overviewPeriod(counts: PeriodCounts | undefined, days: number) {
  function count(value?: number | null) {
    return counts?.period_days === days && typeof value === "number" &&
      Number.isSafeInteger(value) && value >= 0 && value <= counts.verified_users
      ? value : null;
  }
  return {
    active: count(counts?.active_users),
    newUsers: count(counts?.new_users),
    // FT.platform.admin.v1 overview has no daily buckets. Never turn
    // a window total into a data point. A missing day is null, zero is valid.
    activeHistory: [] as readonly (number | null)[],
  };
}
