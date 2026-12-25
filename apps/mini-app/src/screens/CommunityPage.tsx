import { personalProjects, type Workspace } from "../api/ftProjects";
import { useHome } from "../state/homeContext";
import { useEffect, useRef, useState } from "react";
import { parseFormText, readCommunityHome } from "../api/onboarding";
import type { HomeReadResult } from "../api/types";
import { SafeDialog } from "../components/SafeDialog";
import { useI18n } from "../i18n";

type Props = {
  project: string;
  community: string;
  application?: () => void;
  settings?: () => void;
};

function publicContent(home: HomeReadResult) {
  if (home.publication_state === "UNCONFIGURED") return null;
  const rules = home.rules;
  if (home.publication_state !== "PUBLISHED" || !rules ||
      !Number.isSafeInteger(rules.rules_version) || rules.rules_version < 1 ||
      home.rules_version !== rules.rules_version || !rules.form_id?.trim() ||
      (rules.locale !== "ru" && rules.locale !== "en") ||
      typeof rules.locale_fallback !== "boolean" || !rules.rules_text?.trim()) {
    throw Error();
  }
  return rules;
}

function CommunityText({ home }: { home: HomeReadResult }) {
  const en = useI18n().locale === "en";
  const rules = publicContent(home);
  const text = rules && parseFormText(rules.rules_text);
  return (
    <article style={{ overflowWrap: "anywhere", whiteSpace: "pre-wrap" }}>
      <h1>{home.name}</h1>
      {home.description && <p>{home.description}</p>}
      {rules ? (
        <>
          {text && (
            <header lang={rules.locale}>
              <h2>{text.heading}</h2>
              <p>{text.intro}</p>
            </header>
          )}
          <h2>{en ? "Community rules" : "Правила сообщества"}</h2>
          <small>
            {en ? "Rules version" : "Версия правил"} {rules.rules_version} · {rules.locale.toUpperCase()}
            {rules.locale_fallback && (en ? " · Fallback language" : " · Запасной язык")}
          </small>
          <p lang={rules.locale}>{text?.rules_body ?? rules.rules_text}</p>
        </>
      ) : (
        <p>{en ? "The rules haven’t been published yet." : "Правила пока не опубликованы."}</p>
      )}
    </article>
  );
}

// The shared home snapshot may predate a publication. Read the selected
// community on entry and again before preview, without starting an application.
export function CommunityPage({ project, community, application, settings }: Props) {
  const { locale } = useI18n();
  const en = locale === "en";
  const context = useHome();
  const [editing, edit] = useState(false);
  const [home, setHome] = useState<HomeReadResult>();
  const [failed, fail] = useState(false);
  const [preview, show] = useState(false);
  const [request, load] = useState({ preview: false });
  useEffect(() => {
    let live = true;
    readCommunityHome({ kind: "TENANT", tenant_id: project }, community)
      .then(({ result }) => {
        if (!live) return;
        if (result.community_id !== community || !result.name?.trim() ||
            typeof result.description !== "string" || !Array.isArray(result.permitted_actions)) throw Error();
        publicContent(result);
        setHome(result);
        show(request.preview);
      })
      .catch(() => { if (live) fail(true); });
    return () => { live = false; };
  }, [project, community, request]);

  function refresh(open = false) {
    setHome(undefined);
    fail(false);
    load({ preview: open });
  }

  if (failed) return (
    <section className="at-box">
      <p role="alert">{en ? "Could not verify the current community page." : "Не удалось проверить текущую страницу сообщества."}</p>
      <button onClick={() => refresh()}>{en ? "Retry" : "Повторить"}</button>
    </section>
  );
  if (!home) return <p role="status">{en ? "Loading community…" : "Загружаем сообщество…"}</p>;
  const canEdit = settings && home.permitted_actions.some(action =>
    ["CR-04.form.versions.list.v1", "CR-04.form.draft.save.v1", "CR-04.form.publish.v1"].includes(action.command_id));
  const unpublished = home.publication_state === "UNCONFIGURED" &&
    home.onboarding?.state === "NOT_STARTED" && !home.onboarding.submission_id;

  return (
    <section className="at-box">
      <CommunityText home={home} />
      {settings && context.activeProject?.presentation_role === "OWNER" && project.startsWith("ft-project-") && (
        <CommunityEditor project={project} community={community} home={home} en={en}
          editing={editing} edit={edit} saved={() => void context.refreshHome()} />
      )}
      {!editing && <>
      {settings && <button onClick={() => refresh(true)}>{en ? "Preview community" : "Предпросмотр сообщества"}</button>}
      {!unpublished && application && <button onClick={application}>{en ? "My application" : "Моя анкета"}</button>}
      {canEdit && <button onClick={settings}>{en ? "Form settings" : "Настройки анкеты"}</button>}
      <button className="at-link" onClick={() => refresh()}>{en ? "Refresh" : "Обновить"}</button>
      </>}
      <SafeDialog open={preview} title={en ? "Participant view" : "Как видит участник"} onClose={() => show(false)}>
        <CommunityText home={home} />
      </SafeDialog>
    </section>
  );
}


function CommunityEditor({ project, community, home, en, editing, edit, saved }: {
  project: string; community: string; home: HomeReadResult; en: boolean;
  editing: boolean; edit: (value: boolean) => void; saved: () => void;
}) {
  const [version, setVersion] = useState<number>();
  const [name, rename] = useState(home.name);
  const [description, describe] = useState(home.description);
  const [error, fail] = useState("");
  const [busy, wait] = useState(false);
  const writing = useRef(false);
  const controller = useRef<AbortController | null>(null);

  function selected(w: Workspace) {
    return w.selected_project_id === project && w.projects.find(p =>
      p.project_id === project && p.community_id === community && p.state === "ACTIVE" &&
      !p.links_stale && typeof p.description === "string");
  }

  useEffect(() => {
    const abort = new AbortController();
    controller.current = abort;
    personalProjects({ op: "list" }, abort.signal).then(w => {
      const card = selected(w);
      if (!abort.signal.aborted && card && card.name === home.name && card.description === home.description)
        setVersion(w.version);
    }).catch(() => {
      if (!abort.signal.aborted) fail(en ? "Could not check editing access. Refresh this page."
        : "Не удалось проверить доступ к редактированию. Нажмите «Обновить».");
    });
    return () => abort.abort();
  }, [project, community, home, en]);

  const title = name.trim();
  const text = description.trim();
  const invalid = !title || Array.from(title).length > 120 || Array.from(text).length > 2048 ||
    /\p{Cc}/u.test(title + text.replaceAll("\n", ""));
  async function submit() {
    const signal = controller.current?.signal;
    if (!signal || signal.aborted || writing.current || version === undefined || invalid) return;
    writing.current = true;
    wait(true);
    try {
      const result = await personalProjects({ op: "edit", project_id: project,
        expected_version: version, name: title, description: text }, signal);
      if (signal.aborted) return;
      if (!selected(result)) throw Error();
      edit(false);
      saved();
    } catch (e) {
      if (signal.aborted) return;
      setVersion(undefined);
      edit(false);
      fail(e instanceof Error && e.message === "409"
        ? (en ? "Project changed. Refresh before editing." : "Проект изменился. Нажмите «Обновить» перед редактированием.")
        : (en ? "Save not confirmed. Refresh and check the current details."
              : "Сохранение не подтверждено. Нажмите «Обновить» и проверьте данные."));
    }
  }
  if (error) return <p role="alert">{error}</p>;
  if (version === undefined) return null;
  if (!editing) return <button onClick={() => edit(true)}>
    {en ? "Edit community details" : "Изменить название и описание"}
  </button>;
  return (
    <form className="stack-sm" onSubmit={event => { event.preventDefault(); void submit(); }}>
      <p>{en ? "These changes also update the project. Members can see the description."
        : "Название и описание изменятся и в проекте. Описание видно участникам."}</p>
      <label>{en ? "Community name" : "Название сообщества"}
        <input className="field-input" required disabled={busy} value={name} onChange={e => rename(e.target.value)} />
      </label>
      <label>{en ? "Community description" : "Описание сообщества"}
        <textarea className="field-input" rows={4} disabled={busy} value={description}
          onChange={e => describe(e.target.value)} />
      </label>
      {invalid && <p role="alert">{en ? "Use 1–120 characters for the name and up to 2048 for the description. Remove control characters."
        : "Название должно содержать от 1 до 120 символов, описание — до 2048. Уберите управляющие символы."}</p>}
      <button type="submit" disabled={busy || invalid || (title === home.name && text === home.description)}>
        {en ? "Save changes" : "Сохранить изменения"}
      </button>
      <button type="button" disabled={busy} onClick={() => {
        rename(home.name); describe(home.description); edit(false);
      }}>{en ? "Cancel" : "Отмена"}</button>
    </form>
  );
}
