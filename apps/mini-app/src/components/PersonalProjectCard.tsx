import { useState } from "react";
import type { PersonalProject } from "../api/ftProjects";
import { useI18n } from "../i18n";

export function ProjectDescription({ value, change, busy }: {
  value: string;
  change: (text: string) => void;
  busy: boolean;
}) {
  const ru = useI18n().locale === "ru";
  return (
    <label style={{ display: "grid", gap: 8 }}>
      {ru ? "Описание проекта" : "Project description"}
      <textarea
        rows={3}
        maxLength={2048}
        disabled={busy}
        value={value}
        onChange={(e) => change(e.target.value)}
        style={{ font: "inherit", padding: 12, borderRadius: 12, border: "1px solid var(--border-strong)", resize: "vertical" }}
      />
      <small>{ru
        ? "Необязательно. До 2048 символов. Описание может быть видно участникам сообщества."
        : "Optional. Up to 2048 characters. Community members may see this description."}</small>
    </label>
  );
}

export function PersonalProjectCard({ project, busy, editable, save }: {
  project: PersonalProject;
  busy: boolean;
  editable: boolean;
  save: (name: string, description: string) => void;
}) {
  const ru = useI18n().locale === "ru";
  const [editing, edit] = useState(false);
  const [name, rename] = useState(project.name);
  const [description, describe] = useState(project.description ?? "");
  if (project.description === undefined) return null;
  if (!editing || !editable) return (
    <>
      <p style={{ whiteSpace: "pre-wrap", overflowWrap: "anywhere" }}>
        {project.description || (ru ? "Описание пока не добавлено." : "No description yet.")}
      </p>
      {editable && (
        <button className="at-link" type="button" disabled={busy} onClick={() => edit(true)}>
          {ru ? "Редактировать проект" : "Edit project"}
        </button>
      )}
    </>
  );
  const unchanged = name.trim() === project.name && description.trim() === project.description;
  return (
    <form style={{ display: "grid", gap: 12 }} onSubmit={(e) => {
      e.preventDefault();
      if (!busy && name.trim() && !unchanged) save(name.trim(), description.trim());
    }}>
      <label>
        {ru ? "Название проекта" : "Project name"}
        <input required maxLength={120} value={name} disabled={busy} onChange={(e) => rename(e.target.value)} />
      </label>
      <ProjectDescription value={description} change={describe} busy={busy} />
      <button disabled={busy || !name.trim() || unchanged}>
        {busy ? (ru ? "Сохраняем…" : "Saving…") : (ru ? "Сохранить изменения" : "Save changes")}
      </button>
      <button type="button" className="at-link" disabled={busy} onClick={() => {
        rename(project.name);
        describe(project.description ?? "");
        edit(false);
      }}>
        {ru ? "Отмена" : "Cancel"}
      </button>
    </form>
  );
}
