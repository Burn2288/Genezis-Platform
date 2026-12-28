import { useI18n } from "../i18n";

export function S3R6Step({ current, total, testId }: {
  current: number; total: number; testId?: string;
}) {
  const ru = useI18n().locale === "ru";
  if (total < 2 || current < 1 || current > total) return null;
  return <div className="s3-progress" role="status" data-testid={testId}>
    <span>{ru ? `Шаг ${current} из ${total}` : `Step ${current} of ${total}`}</span>
    <progress aria-hidden="true" value={current} max={total} />
  </div>;
}
