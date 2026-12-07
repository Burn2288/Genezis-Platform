import { useEffect, useMemo, useState, type FormEvent } from "react";
import { StatusBadge, type StatusTone } from "./StatusBadge";

export interface PolicySpaceOption {
  resource_id: string;
  name: string;
  kind: string;
  navigation_only: boolean;
  acl_scope: string;
}

export interface PolicyRevisionSummary {
  policy_id: string;
  policy_revision: number;
  version: number;
  state: string;
  initial_space_ids: string[];
  published_by?: string;
}

export interface InitialSpacesPolicyPanelProps {
  locale: "ru" | "en";
  communityId: string;
  activePolicy: PolicyRevisionSummary | null;
  policies: PolicyRevisionSummary[];
  spaces: PolicySpaceOption[];
  canPublish: boolean;
  busy: boolean;
  feedback: string | null;
  error: string | null;
  onPublish: (initialSpaceIds: string[], stepUpProofId: string) => Promise<void>;
}

interface PolicyPanelCopy {
  readonly heading: string;
  readonly subtitle: string;
  readonly activeRevisionLabel: string;
  readonly noActivePolicy: string;
  readonly revisionPrefix: string;
  readonly versionPrefix: string;
  readonly pinningNotice: string;
  readonly selectSpacesLabel: string;
  readonly navOnlyBadge: string;
  readonly navOnlyHint: string;
  readonly stepUpLabel: string;
  readonly stepUpPlaceholder: string;
  readonly stepUpHint: string;
  readonly publishBtn: string;
  readonly publishingBtn: string;
  readonly readOnlyNotice: string;
  readonly historyHeading: string;
  readonly historyEmpty: string;
  readonly publishedByLabel: string;
  readonly spacesCountLabel: string;
  readonly statePublished: string;
  readonly stateSuperseded: string;
  readonly stateDraft: string;
  readonly kindPrivateChat: string;
  readonly kindChannel: string;
  readonly kindApp: string;
  readonly kindForumTopic: string;
  readonly noSpacesAvailable: string;
}

const COPY: Record<"ru" | "en", PolicyPanelCopy> = {
  ru: {
    heading: "Политика стартовых пространств",
    subtitle:
      "Определяет набор пространств, на которые новые одобренные участники получают стартовые гранты.",
    activeRevisionLabel: "Активная ревизия политики",
    noActivePolicy: "Опубликованная политика стартовых пространств ещё не задана.",
    revisionPrefix: "Ревизия",
    versionPrefix: "v",
    pinningNotice:
      "Публикация новой ревизии применяется только к новым вступлениям и не переписывает уже выданные стартовые гранты прежних участников.",
    selectSpacesLabel: "Стартовые пространства для новой ревизии",
    navOnlyBadge: "Только навигация — не стартовый",
    navOnlyHint:
      "Топики форума служат только для навигации и не могут быть включены в стартовые гранты.",
    stepUpLabel: "Подтверждение Step-Up (proof_id)",
    stepUpPlaceholder: "Введите одноразовый proof_id Step-Up…",
    stepUpHint:
      "Для публикации новой ревизии политики требуется свежее одноразовое подтверждение Step-Up.",
    publishBtn: "Опубликовать ревизию политики",
    publishingBtn: "Публикация…",
    readOnlyNotice:
      "Режим только для чтения: публикация новой ревизии доступна только при наличии права community.initial_spaces.publish.",
    historyHeading: "История ревизий политики",
    historyEmpty: "История ревизий пока пуста.",
    publishedByLabel: "Опубликовал",
    spacesCountLabel: "Пространств",
    statePublished: "Опубликована",
    stateSuperseded: "Заменена",
    stateDraft: "Черновик",
    kindPrivateChat: "Приватный чат",
    kindChannel: "Канал",
    kindApp: "Приложение",
    kindForumTopic: "Топик форума",
    noSpacesAvailable: "В этом сообществе нет доступных пространств.",
  },
  en: {
    heading: "Starter Spaces Policy",
    subtitle:
      "Defines which spaces newly approved applicants receive starter access grants for.",
    activeRevisionLabel: "Active policy revision",
    noActivePolicy: "No starter spaces policy revision has been published yet.",
    revisionPrefix: "Revision",
    versionPrefix: "v",
    pinningNotice:
      "Publishing a new revision affects future admissions only and never rewrites pinned starter grants already issued to prior entrants.",
    selectSpacesLabel: "Starter spaces for the next revision",
    navOnlyBadge: "Navigation only — not starter",
    navOnlyHint:
      "Forum topics are navigation-only and cannot be included in starter space grants.",
    stepUpLabel: "Step-Up confirmation (proof_id)",
    stepUpPlaceholder: "Enter single-use Step-Up proof_id…",
    stepUpHint:
      "A fresh single-use Step-Up proof is required to publish a new starter policy revision.",
    publishBtn: "Publish Policy Revision",
    publishingBtn: "Publishing…",
    readOnlyNotice:
      "Read-only view: publishing a new revision requires the community.initial_spaces.publish capability.",
    historyHeading: "Policy Revision History",
    historyEmpty: "No policy revisions recorded yet.",
    publishedByLabel: "Published by",
    spacesCountLabel: "Spaces",
    statePublished: "Published",
    stateSuperseded: "Superseded",
    stateDraft: "Draft",
    kindPrivateChat: "Private chat",
    kindChannel: "Channel",
    kindApp: "App",
    kindForumTopic: "Forum topic",
    noSpacesAvailable: "No spaces available in this community.",
  },
};

function policyStateMeta(
  state: string,
  copy: PolicyPanelCopy,
): { tone: StatusTone; icon: string; label: string } {
  switch (state.toUpperCase()) {
    case "PUBLISHED":
    case "ACTIVE":
      return { tone: "ok", icon: "✓", label: copy.statePublished };
    case "SUPERSEDED":
      return { tone: "neutral", icon: "•", label: copy.stateSuperseded };
    case "DRAFT":
      return { tone: "info", icon: "…", label: copy.stateDraft };
    default:
      return { tone: "neutral", icon: "•", label: state };
  }
}

function formatSpaceKind(kind: string, copy: PolicyPanelCopy): string {
  switch (kind.toUpperCase()) {
    case "PRIVATE_CHAT":
      return copy.kindPrivateChat;
    case "CHANNEL":
      return copy.kindChannel;
    case "APP":
      return copy.kindApp;
    case "FORUM_TOPIC":
      return copy.kindForumTopic;
    default:
      return kind;
  }
}

export function InitialSpacesPolicyPanel({
  locale,
  communityId,
  activePolicy,
  policies,
  spaces,
  canPublish,
  busy,
  feedback,
  error,
  onPublish,
}: InitialSpacesPolicyPanelProps) {
  const copy = COPY[locale];

  const activeIdsKey = useMemo(
    () => (activePolicy ? activePolicy.initial_space_ids.join(",") : ""),
    [activePolicy],
  );

  const [selectedSpaceIds, setSelectedSpaceIds] = useState<string[]>(() =>
    activePolicy ? [...activePolicy.initial_space_ids] : [],
  );
  const [stepUpProofId, setStepUpProofId] = useState<string>("");

  useEffect(() => {
    setSelectedSpaceIds(activePolicy ? [...activePolicy.initial_space_ids] : []);
  }, [activePolicy?.policy_id, activePolicy?.policy_revision, activeIdsKey]);

  const spaceNameMap = useMemo(() => {
    const map = new Map<string, string>();
    for (const s of spaces) {
      map.set(s.resource_id, s.name);
    }
    return map;
  }, [spaces]);

  const selectedSet = useMemo(() => new Set(selectedSpaceIds), [selectedSpaceIds]);

  const sortedHistory = useMemo(
    () =>
      [...policies].sort(
        (a, b) => b.policy_revision - a.policy_revision || b.version - a.version,
      ),
    [policies],
  );

  const handleToggleSpace = (resourceId: string) => {
    setSelectedSpaceIds((prev) =>
      prev.includes(resourceId)
        ? prev.filter((id) => id !== resourceId)
        : [...prev, resourceId],
    );
  };

  const handleSubmit = async (ev: FormEvent<HTMLFormElement>) => {
    ev.preventDefault();
    if (!canPublish || busy) {
      return;
    }
    const proof = stepUpProofId.trim();
    if (selectedSpaceIds.length === 0 || proof.length === 0) {
      return;
    }
    await onPublish([...selectedSpaceIds], proof);
    setStepUpProofId("");
  };

  const activeMeta = activePolicy ? policyStateMeta(activePolicy.state, copy) : null;

  return (
    <section
      className="card stack-sm policy-panel"
      data-testid="spaces-policy-panel"
      aria-label={copy.heading}
      style={{ minWidth: 0, maxWidth: "100%", boxSizing: "border-box" }}
    >
      <div className="stack-xs" style={{ minWidth: 0 }}>
        <h2 style={{ margin: 0, fontSize: "1.0625rem" }}>{copy.heading}</h2>
        <p className="text-muted text-sm" style={{ margin: 0 }}>
          {copy.subtitle}
        </p>
      </div>

      {/* Active Policy Revision Summary */}
      <div
        className="card-subtle stack-xs"
        data-testid="policy-active-revision"
        style={{ minWidth: 0, maxWidth: "100%", boxSizing: "border-box" }}
      >
        <div
          className="row-between"
          style={{
            display: "flex",
            flexWrap: "wrap",
            alignItems: "center",
            justifyContent: "space-between",
            gap: "8px",
            minWidth: 0,
          }}
        >
          <span className="text-xs text-muted">
            {copy.activeRevisionLabel} ({communityId})
          </span>
          {activePolicy && activeMeta ? (
            <StatusBadge
              tone={activeMeta.tone}
              icon={activeMeta.icon}
              label={`${activeMeta.label} · ${copy.revisionPrefix} ${activePolicy.policy_revision} (${copy.versionPrefix}${activePolicy.version})`}
              role="status"
            />
          ) : (
            <StatusBadge tone="neutral" icon="•" label={copy.noActivePolicy} role="status" />
          )}
        </div>

        {activePolicy && (
          <div className="text-xs" style={{ overflowWrap: "anywhere" }}>
            <strong>{copy.spacesCountLabel}:</strong>{" "}
            {activePolicy.initial_space_ids
              .map((rid) => spaceNameMap.get(rid) ?? rid)
              .join(", ")}
          </div>
        )}

        <p className="text-xs text-muted" style={{ margin: 0 }}>
          {copy.pinningNotice}
        </p>
      </div>

      {feedback && (
        <div
          className="card-subtle state-panel--ok text-xs"
          role="status"
          aria-live="polite"
          style={{ minWidth: 0, maxWidth: "100%", boxSizing: "border-box", overflowWrap: "anywhere" }}
        >
          {feedback}
        </div>
      )}

      {error && (
        <div
          className="card-subtle state-panel--danger text-xs"
          role="alert"
          style={{ minWidth: 0, maxWidth: "100%", boxSizing: "border-box", overflowWrap: "anywhere" }}
        >
          {error}
        </div>
      )}

      {/* Space Selection + Publish Form */}
      <form
        className="stack-sm"
        onSubmit={(ev) => void handleSubmit(ev)}
        noValidate
        style={{ minWidth: 0, maxWidth: "100%", boxSizing: "border-box" }}
      >
        <div className="stack-xs" style={{ minWidth: 0 }}>
          <strong className="text-sm">{copy.selectSpacesLabel}</strong>
          {spaces.length === 0 ? (
            <p className="text-xs text-muted" style={{ margin: 0 }}>
              {copy.noSpacesAvailable}
            </p>
          ) : (
            <div className="stack-xs" style={{ minWidth: 0 }}>
              {spaces.map((s) => {
                const isNavOnly =
                  s.navigation_only || s.kind.toUpperCase() === "FORUM_TOPIC";
                const checked = !isNavOnly && selectedSet.has(s.resource_id);
                return (
                  <label
                    key={s.resource_id}
                    className="card-subtle touch-target"
                    style={{
                      display: "flex",
                      flexWrap: "wrap",
                      alignItems: "center",
                      justifyContent: "space-between",
                      gap: "8px",
                      minHeight: "44px",
                      minWidth: 0,
                      maxWidth: "100%",
                      boxSizing: "border-box",
                      cursor: !canPublish || busy || isNavOnly ? "not-allowed" : "pointer",
                      opacity: isNavOnly ? 0.8 : 1,
                    }}
                  >
                    <span
                      style={{
                        display: "flex",
                        alignItems: "center",
                        gap: "10px",
                        minWidth: 0,
                        flex: "1 1 160px",
                      }}
                    >
                      <input
                        type="checkbox"
                        data-testid={`policy-space-toggle-${s.resource_id}`}
                        checked={checked}
                        disabled={!canPublish || busy || isNavOnly}
                        onChange={() => handleToggleSpace(s.resource_id)}
                        style={{ width: "20px", height: "20px", flexShrink: 0 }}
                      />
                      <span style={{ minWidth: 0, overflowWrap: "anywhere" }}>
                        <strong className="text-sm">{s.name}</strong>
                        <span className="text-xs text-muted" style={{ display: "block" }}>
                          {formatSpaceKind(s.kind, copy)} · {s.acl_scope}
                        </span>
                      </span>
                    </span>

                    {isNavOnly && (
                      <StatusBadge
                        tone="warn"
                        icon="!"
                        label={copy.navOnlyBadge}
                      />
                    )}
                  </label>
                );
              })}
            </div>
          )}
          <p className="text-xs text-muted" style={{ margin: 0 }}>
            {copy.navOnlyHint}
          </p>
        </div>

        {canPublish ? (
          <div className="stack-sm" style={{ minWidth: 0 }}>
            <label className="field-group stack-xs" htmlFor="policy-stepup-proof-field">
              <span className="text-xs" style={{ fontWeight: 600 }}>
                {copy.stepUpLabel}
              </span>
              <input
                id="policy-stepup-proof-field"
                type="text"
                className="input"
                data-testid="policy-stepup-proof-input"
                value={stepUpProofId}
                onChange={(ev) => setStepUpProofId(ev.target.value)}
                placeholder={copy.stepUpPlaceholder}
                disabled={busy}
                style={{
                  width: "100%",
                  maxWidth: "100%",
                  minWidth: 0,
                  minHeight: "44px",
                  boxSizing: "border-box",
                }}
              />
              <span className="text-xs text-muted">{copy.stepUpHint}</span>
            </label>

            <button
              type="submit"
              className="btn btn-primary touch-target"
              data-testid="policy-publish-btn"
              disabled={busy || selectedSpaceIds.length === 0 || stepUpProofId.trim().length === 0}
              style={{ minHeight: "44px", width: "100%", maxWidth: "100%", boxSizing: "border-box" }}
            >
              {busy ? copy.publishingBtn : copy.publishBtn}
            </button>
          </div>
        ) : (
          <p className="text-xs text-muted" style={{ margin: 0 }}>
            {copy.readOnlyNotice}
          </p>
        )}
      </form>

      {/* Policy Revision History */}
      <div className="stack-xs" style={{ minWidth: 0 }}>
        <strong className="text-sm">{copy.historyHeading}</strong>
        {sortedHistory.length === 0 ? (
          <p className="text-xs text-muted" style={{ margin: 0 }}>
            {copy.historyEmpty}
          </p>
        ) : (
          <ul
            data-testid="policy-history-list"
            className="stack-xs"
            style={{ listStyle: "none", margin: 0, padding: 0, minWidth: 0 }}
          >
            {sortedHistory.map((rev) => {
              const meta = policyStateMeta(rev.state, copy);
              return (
                <li
                  key={`${rev.policy_id}-${rev.policy_revision}`}
                  className="card-subtle stack-xs"
                  style={{ minWidth: 0, maxWidth: "100%", boxSizing: "border-box" }}
                >
                  <div
                    style={{
                      display: "flex",
                      flexWrap: "wrap",
                      alignItems: "center",
                      justifyContent: "space-between",
                      gap: "8px",
                      minWidth: 0,
                    }}
                  >
                    <strong className="text-xs" style={{ overflowWrap: "anywhere" }}>
                      {copy.revisionPrefix} {rev.policy_revision} ({copy.versionPrefix}
                      {rev.version})
                    </strong>
                    <StatusBadge tone={meta.tone} icon={meta.icon} label={meta.label} />
                  </div>
                  <div className="text-xs" style={{ overflowWrap: "anywhere" }}>
                    {rev.initial_space_ids
                      .map((rid) => spaceNameMap.get(rid) ?? rid)
                      .join(", ")}
                  </div>
                  {rev.published_by && (
                    <div className="text-xs text-muted" style={{ overflowWrap: "anywhere" }}>
                      {copy.publishedByLabel}: {rev.published_by}
                    </div>
                  )}
                </li>
              );
            })}
          </ul>
        )}
      </div>
    </section>
  );
}

export default InitialSpacesPolicyPanel;
