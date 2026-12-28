import { useEffect, useRef, useState } from "react";
import { SafeDialog } from "./SafeDialog";

export function R81Help({ ru }: { ru: boolean }) {
  const [open, setOpen] = useState(false);
  const trigger = useRef<HTMLButtonElement>(null);
  const origin = useRef<{
    element: HTMLElement;
    x: number;
    y: number;
  } | null>(null);

  const title = ru ? "Поиск и показатели" : "Search and metrics";

  const sections = ru ? [
    ["Поиск", "Введите название или часть описания. Нажмите на найденный раздел, чтобы открыть его."],
    ["Статистика", "Заголовок открывает подробности. Нажимайте на период, чтобы выбрать 7 дней, 30 дней или 24 часа."],
    ["Активные и новые", "Активные заходили за выбранный период, новые зарегистрировались за это время. В подробной статистике доля новых считается от всех подтверждённых пользователей. Нажмите на число, чтобы открыть список."],
    ["Участники проектов", "Кнопка «Участники ↻» покажет текущий состав активных проектов без повторов. Период на него не влияет. «Новые ↻» вернёт прежний показатель."],
  ] : [
    ["Search", "Enter a section name or part of its description. Select a result to open it."],
    ["Statistics", "Select the title for details. Tap the period to cycle through 7 days, 30 days and 24 hours."],
    ["Active and new users", "Active users visited during the period. New users registered during it. In detailed statistics, their share is based on all verified users. Select a count to see the list."],
    ["Project members", "Members ↻ shows current members of active projects, counted once regardless of period. New users ↻ switches back."],
  ];

  function remember(button: HTMLButtonElement) {
    const active = document.activeElement;
    const input = button.parentElement?.querySelector<HTMLInputElement>(
      'input[type="search"]',
    );
    origin.current = {
      element: input && active === input ? input : button,
      x: window.scrollX,
      y: window.scrollY,
    };
  }

  useEffect(() => {
    if (open || !origin.current) return;
    const saved = origin.current;
    const frame = window.requestAnimationFrame(() => {
      origin.current = null;
      const element = saved.element.isConnected
        ? saved.element
        : trigger.current;
      element?.focus({ preventScroll: true });
      window.scrollTo({
        left: saved.x,
        top: saved.y,
        behavior: "instant",
      });
    });
    return () => window.cancelAnimationFrame(frame);
  }, [open]);

  return (
    <>
      <button
        ref={trigger}
        type="button"
        className="s2-question r7-icon-action"
        aria-label={ru ? "Помощь по поиску и показателям" : "Search and metrics help"}
        aria-haspopup="dialog"
        aria-expanded={open}
        onPointerDown={event => remember(event.currentTarget)}
        onPointerCancel={() => { origin.current = null; }}
        onClick={event => {
          if (event.detail === 0 || !origin.current) {
            remember(event.currentTarget);
          }
          setOpen(true);
        }}
      >
        ?
      </button>
      <SafeDialog
        open={open}
        title={title}
        closeLabel={ru ? "Закрыть" : "Close"}
        onClose={() => setOpen(false)}
        testId="r81-admin-search-help"
      >
        <div
          style={{
            display: "grid",
            gridTemplateColumns: "minmax(0, 1fr)",
            gap: 12,
            minWidth: 0,
            overflowWrap: "anywhere",
          }}
        >
          {sections.map(([heading, body]) => (
            <section key={heading} style={{ minWidth: 0 }}>
              <h3
                style={{
                  margin: 0,
                  fontSize: 15,
                  fontWeight: 600,
                  lineHeight: 1.35,
                }}
              >
                {heading}
              </h3>
              <p
                style={{
                  margin: "4px 0 0",
                  fontSize: 14,
                  fontWeight: 400,
                  lineHeight: 1.45,
                  color: "var(--r6-muted, var(--r3-muted, #adb5c3))",
                }}
              >
                {body}
              </p>
            </section>
          ))}
        </div>
      </SafeDialog>
    </>
  );
}
