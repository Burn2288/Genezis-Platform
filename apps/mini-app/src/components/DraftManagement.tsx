import { useState } from "react";

export function DraftManagement({ name, ru, busy, discard }: {
  name: string; ru: boolean; busy: boolean; discard: () => void;
}) {
  const [confirm, ask] = useState(false);
  return <details className="r4-card" onToggle={e => {
    if (!e.currentTarget.open) ask(false);
  }}>
    <summary>{ru ? "Управление" : "Manage"}</summary>
    <details className="at-box" onToggle={e => {
      if (!e.currentTarget.open) ask(false);
    }}>
      <summary>{ru ? "Настройки" : "Settings"}</summary>
      {!confirm ? <button type="button" className="r4-secondary" disabled={busy}
        onClick={() => ask(true)}>{ru ? "Удалить черновик" : "Delete draft"}</button> :
        <section className="r6-stack" aria-busy={busy}>
          <p role="alert">{ru ? "Удалить черновик «" : "Delete draft “"}<bdi>{name}</bdi>
            {ru ? "»? Название и описание будут удалены без возможности восстановления. Другие проекты не изменятся."
              : "”? Its name and description will be permanently deleted. Other projects will be unchanged."}</p>
          <button type="button" className="r4-secondary" disabled={busy} onClick={() => ask(false)}>
            {ru ? "Отмена" : "Cancel"}
          </button>
          <button type="button" className="r4-primary" disabled={busy} onClick={discard}>
            {ru ? "Подтвердить удаление" : "Confirm deletion"}
          </button>
        </section>}
    </details>
  </details>;
}
