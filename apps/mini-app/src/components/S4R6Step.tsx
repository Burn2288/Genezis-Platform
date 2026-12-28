type StepProps = { ru: boolean; current: number; total: number; label: string };

export function S4R6Step({ ru, current, total, label }: StepProps) {
  return <div className="s4r6-step" role="status">
    <span>{ru ? "Шаг" : "Step"} {current} / {total} · {label}</span>
    <progress aria-hidden="true" max={total} value={current} />
  </div>;
}
