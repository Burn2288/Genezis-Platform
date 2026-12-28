import "../components/s4.css";
import { OwnRestrictions } from "./OwnRestrictions";
import { useSession } from "../state/sessionContext";
import { MemberGroupEntry } from "./MemberGroupEntry";
import { CommunityEntryPolicy } from "./CommunityEntryPolicy";
import { personalProjects, type Workspace } from "../api/ftProjects";
import { useHome } from "../state/homeContext";
import { useEffect, useRef, useState } from "react";
import { parseFormText, readCommunityHome } from "../api/onboarding";
import type { HomeReadResult } from "../api/types";
import { routeToPath } from "../router";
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
    <article className="s4-panel" style={{ overflowWrap: "anywhere", whiteSpace: "pre-wrap" }}>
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

function PublicationStatus({ home, manager, formSettings, application }: {
  home: HomeReadResult; manager: boolean; formSettings: boolean; application: boolean;
}) {
  const { locale, formatUtcDateTime } = useI18n();
  const en = locale === "en";
  const published = home.publication_state === "PUBLISHED";
  const canPublish = formSettings && home.permitted_actions.some(a => a.command_id === "CR-04.form.publish.v1");
  const actions = Array.isArray(home.actions) ? home.actions : [];
  const support = actions.includes("SUPPORT") && home.permitted_actions.some(a =>
    ["portal.support.self", "CR-11.ticket.create.v1"].includes(a.command_id));
  const observed = typeof home.observed_at === "string" && Number.isFinite(Date.parse(home.observed_at))
    && (home.observation === "PRESENT" || home.observation === "ABSENT");
  const grant = {
    NONE: ["не выдан", "not granted"], PENDING: ["ожидает решения", "pending"],
    GRANTED: ["выдан", "granted"], REVOKED: ["отозван", "revoked"], EXPIRED: ["истёк", "expired"],
  }[home.grant?.state]?.[en ? 1 : 0];

  return (
    <section className="stack-sm" data-testid="community-publication">
      <h2>{published
        ? (en ? "Form and rules published in the Mini App" : "Анкета и правила опубликованы в Mini App")
        : (en ? "Form not published" : "Анкета не опубликована")}</h2>
      {!published && manager && canPublish && <p>{en
        ? "Save a draft in Form settings, then confirm publication under Versions and publication."
        : "Сохраните черновик в «Настройках анкеты» и подтвердите публикацию в разделе «Версии и публикация»."}</p>}
      {!published && !canPublish && <p>{en
        ? "Ask a project manager with publishing access to publish the form, then refresh this page."
        : "Попросите администратора с правом публикации опубликовать анкету, затем обновите страницу."}</p>}
      {manager && <small>{en
        ? "Telegram delivery and group access are checked separately."
        : "Публикация не подтверждает отправку в Telegram или допуск в группу."}</small>}
      {grant && <p>{en ? "Your community access" : "Ваш допуск в сообщество"} · {grant}</p>}
      <p>{observed ? <>
        {home.observation === "PRESENT"
          ? (en ? "You were a Telegram chat member at the last check." : "На момент проверки вы состояли в чате Telegram.")
          : (en ? "You were not a Telegram chat member at the last check." : "На момент проверки вы не состояли в чате Telegram.")}
        {" "}{formatUtcDateTime(home.observed_at)}
      </> : (en ? "Your Telegram membership is unconfirmed." : "Ваше участие в чате Telegram не подтверждено.")}</p>
      {published && application && actions.some(a => ["START", "RESUME", "REENTER"].includes(a)) &&
        <p>{en ? "If the Telegram link is unavailable, open My application here in the Mini App."
          : "Если ссылка в Telegram недоступна, откройте «Моя анкета» здесь, в Mini App."}</p>}
      {support && <a className="btn btn-secondary" href={routeToPath({ kind: "support" })}>
        {en ? "Open support" : "Открыть поддержку"}
      </a>}
    </section>
  );
}

// The shared home snapshot may predate a publication. Read the selected
// community on entry and again before preview, without starting an application.
export function CommunityPage({ project, community, application, settings }: Props) {
  const { locale } = useI18n();
  const en = locale === "en";
  const context = useHome();
  const session = useSession();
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
  const params = new URLSearchParams(window.location.search);
  const invited = params.has("community_id") || params.has("project_id");
  if (invited && (params.getAll("community_id").length !== 1 || params.get("community_id") !== community ||
      params.getAll("project_id").length !== 1 || params.get("project_id") !== project)) {
    return <p role="alert">{en ? "Choose the community named in your invitation."
      : "Выберите сообщество, указанное в приглашении."}</p>;
  }
  const subject = context.homeContext?.subject_id;
  // OnboardingWorkspaceView remounts this page on session or community change.
  // Use the fresh page response, including after Refresh, never a cached home snapshot.
  const ownView = (!settings && context.activeProject?.presentation_role === "MEMBER") ||
    (project.startsWith("ft-project-") && context.activeProject?.presentation_role === "OWNER");
  const showOwnRestrictions = ownView && session.authenticated && session.sessionKey && session.subjectId &&
    subject === session.subjectId && context.viewState === "READY" && !context.isOffline && !context.lastError &&
    context.activeProject?.state === "ACTIVE" &&
    context.activeProject.project_id === project && context.activeProject.community_id === community &&
    context.homeContext?.active_project_id === project && context.homeContext.active_community_id === community &&
    context.activeProjectId === project && context.activeCommunityId === community;
  const canList = !settings && subject && context.hasPermittedAction("space.list") &&
    home.permitted_actions.some(a => a.command_id === "space.list") && home.grant?.state === "GRANTED";
  const canEdit = settings && home.permitted_actions.some(action =>
    ["CR-04.form.versions.list.v1", "CR-04.form.draft.save.v1", "CR-04.form.publish.v1"].includes(action.command_id));
  const unpublished = home.publication_state === "UNCONFIGURED" &&
    home.onboarding?.state === "NOT_STARTED" && !home.onboarding.submission_id;

  return (
    <section className="at-box s3-scope s3-community">
      {invited && !settings && <header>
        <h2>{en ? "Community invitation" : "Приглашение в сообщество"}</h2>
        <p>{en ? "Read the description and rules before applying. Opening this invitation grants no access."
          : "Перед подачей анкеты прочитайте описание и правила. Открытие приглашения не даёт доступа."}</p>
      </header>}
      {settings ? !editing && <>
        <h1>{home.name}</h1>
        <div className="r4-tabs row-wrap">
          <strong>{en ? "Management" : "Управление"}</strong>
          <button type="button" className="r4-secondary" onClick={() => refresh(true)}>
            {en ? "Participant view" : "Как видит участник"}
          </button>
        </div>
        {!home.permitted_actions.some(a => a.command_id === "CR-04.form.publish.v1") &&
          <p className="r4-hint">{en ? "Publishing permission is missing." : "Нет права на публикацию анкеты."}</p>}
        {!context.hasPermittedAction("entry.manage") &&
          <p className="r4-hint">{en ? "Entry settings require management access." : "Для изменения режима нужны права управления вступлением."}</p>}
      </> : <CommunityText home={home} />}
      {!editing && <PublicationStatus home={home} manager={!!settings}
        formSettings={!!canEdit} application={!!application} />}
      {!editing && showOwnRestrictions && subject && (context.activeProject?.presentation_role === "OWNER" &&
        !("own_restrictions" in home && home.own_restrictions) ? (
        <details className="card">
          <summary style={{ cursor: "pointer", paddingBlock: 12 }}>
            {en ? "My restrictions" : "Мои ограничения"}
          </summary>
          <p role="status">{en
            ? "Group status is unavailable. Check the bot connection and group permissions in project settings."
            : "Статус группы недоступен. Проверьте подключение бота и его права в группе в настройках проекта."}</p>
        </details>
      ) : (
        <OwnRestrictions
          key={JSON.stringify([session.sessionKey, subject, project, community])}
          subject={subject}
          tenant={project}
          community={community}
          locale={locale}
          snapshot={"own_restrictions" in home ? home.own_restrictions : undefined}
        />
      ))}
      {canList && subject && <MemberGroupEntry project={project} community={community} subject={subject} en={en} />}
      {settings && context.activeProject?.presentation_role === "OWNER" && project.startsWith("ft-project-") && (
        <CommunityEditor project={project} community={community} home={home} en={en}
          editing={editing} edit={edit} saved={() => void context.refreshHome()} />
      )}
      {!editing && <>
      {settings && ["entry.manage", "moderation.restrict", "operation.read"].some(right =>
        context.hasPermittedAction(right) && home.permitted_actions.some(a => a.command_id === right)) && (
        <CommunityEntryPolicy project={project} community={community}
          owner={!!(session.operatorUI && session.authenticated && subject && session.subjectId === subject &&
            project.startsWith("ft-project-") && context.activeProject?.presentation_role === "OWNER" &&
            context.activeProject.state === "ACTIVE" && context.activeProjectId === project &&
            context.activeCommunityId === community)} />
      )}
      {!unpublished && application && <button className={canList || settings ? "r4-secondary" : "r4-primary"} onClick={application}>{en ? "My application" : "Моя анкета"}</button>}
      {canEdit && <button className="at-link" onClick={settings}>{en ? "Form settings" : "Настройки анкеты"}</button>}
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
  const badName = !title || Array.from(title).length > 120 || /\p{Cc}/u.test(title);
  const badDescription = Array.from(text).length > 2048 || /\p{Cc}/u.test(text.replaceAll("\n", ""));
  const invalid = badName || badDescription;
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
    <form data-r4-level="community-edit" className="r4-form stack-sm" onSubmit={event => { event.preventDefault(); void submit(); }}>
      <button data-r4-back type="button" className="r4-back" disabled={busy} onClick={() => edit(false)}>
        {en ? "Management" : "К управлению"}</button>
      <h2>{en ? "Community details" : "Название и описание"}</h2>
      <p>{en ? "These changes also update the project. Members can see the description."
        : "Название и описание изменятся и в проекте. Описание видно участникам."}</p>
      <label>{en ? "Community name" : "Название сообщества"}
        <input className="field-input" required disabled={busy} value={name} aria-invalid={badName} onChange={e => rename(e.target.value)} />
        {badName && <small role="alert">{en ? "Use 1–120 characters without control characters." : "Введите от 1 до 120 символов без управляющих знаков."}</small>}
      </label>
      <label>{en ? "Community description" : "Описание сообщества"}
        <textarea className="field-input" rows={4} disabled={busy} aria-invalid={badDescription} value={description}
          onChange={e => describe(e.target.value)} />
      </label>
      <small className="r6-meta">{Array.from(text).length} / 2048</small>
      {badDescription && <p role="alert">{en ? "Use up to 2048 characters. Remove control characters."
        : "Введите до 2048 символов. Уберите управляющие знаки."}</p>}
      <button type="submit" disabled={busy || invalid || (title === home.name && text === home.description)}>
        {en ? "Save changes" : "Сохранить изменения"}
      </button>
      <button type="button" disabled={busy} onClick={() => {
        rename(home.name); describe(home.description); edit(false);
      }}>{en ? "Discard changes" : "Отменить изменения"}</button>
    </form>
  );
}
