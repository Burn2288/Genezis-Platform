import { useEffect, useState } from "react";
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
      {settings && <button onClick={() => refresh(true)}>{en ? "Preview community" : "Предпросмотр сообщества"}</button>}
      {!unpublished && application && <button onClick={application}>{en ? "My application" : "Моя анкета"}</button>}
      {canEdit && <button onClick={settings}>{en ? "Form settings" : "Настройки анкеты"}</button>}
      <button className="at-link" onClick={() => refresh()}>{en ? "Refresh" : "Обновить"}</button>
      <SafeDialog open={preview} title={en ? "Participant view" : "Как видит участник"} onClose={() => show(false)}>
        <CommunityText home={home} />
      </SafeDialog>
    </section>
  );
}
