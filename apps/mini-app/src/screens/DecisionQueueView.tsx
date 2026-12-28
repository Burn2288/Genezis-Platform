import "../components/S4R6.css";
import { R3Title } from "../components/R3";
import "../components/s4.css";
/**
 * DEV-30 S3 Access Decision Queue Workspace (`/app/queue`).
 *
 * Server-backed reviewer workspace using `CR-06.access.projection.v1` (`QUEUE` / `DETAIL`),
 * `CR-06.access.list.v1`, `CR-07.request.decide.v1`, `CR-07.request.override.v1`,
 * and `CR-10.operation.read.v1`.
 *
 * Strictly zero static request arrays, zero browser storage tokens, and explicit
 * 3-axis status separation (System Decision vs Linked Operation vs Telegram Observation).
 */
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { isApiError } from "../api/client";
import {
  listAccessRequests,
  readAccessProjection,
  type AccessProjectionResult,
  type AccessQueueStateFilter,
  type AccessRequestProjectionItem,
} from "../api/accessQueue";
import type { ApiError } from "../api/types";
import { useI18n } from "../i18n";
import { QUEUE_COPY, formatApplicantLabel, formatResourceLabel } from "../i18n/queueCopy";
import { useHome } from "../state/homeContext";
import { useSession } from "../state/sessionContext";
import { StatusBadge } from "../components/StatusBadge";
import {
  EmptyState,
  ErrorState,
  LoadingState,
  OfflineLimitedBanner,
} from "../components/StateViews";
import { useLiveAnnouncer } from "../components/LiveAnnouncer";
import {
  AccessRequestDetailCard,
  appSectionName,
  linkedOperationTone,
  requestStateTone,
  telegramObservationTone,
} from "./AccessRequestDetailCard";

export interface DecisionQueueViewProps {
  readonly onBack?: () => void;
  readonly onOpenEntryControl?: () => void;
}

type LoadPhase = "LOADING" | "READY" | "FORBIDDEN" | "OFFLINE_LIMITED" | "ERROR";

type QueueFilterTab = "ALL" | "PENDING" | "PROCESSED" | "APPROVED" | "DECLINED";

const FILTER_TABS: readonly QueueFilterTab[] = [
  "ALL",
  "PENDING",
  "PROCESSED",
  "APPROVED",
  "DECLINED",
];

const ALPHA_RESOURCE_IDS = [
  "res-alpha-1",
  "res-alpha-basic",
  "res-alpha-channel",
  "res-alpha-discussion",
] as const;

const BETA_RESOURCE_IDS = ["res-beta-1"] as const;

export function DecisionQueueView({
  onBack,
  onOpenEntryControl,
}: DecisionQueueViewProps) {
  const { locale, formatUtcDateTime } = useI18n();
  const copy = QUEUE_COPY[locale];
  const home = useHome();
  const session = useSession();
  const { announce } = useLiveAnnouncer();

  const tenantId = session.operatorUI ? home.activeProjectId ?? "" :
    home.activeProjectId ??
    home.homeContext?.active_project_id ??
    session.defaultTenantId ??
    "proj-alpha";

  const [selectedResourceId, setSelectedResourceId] = useState<string>("ALL");
  const [stateFilter, setStateFilter] = useState<QueueFilterTab>("ALL");

  const [query, search] = useState("");
  const [manual, setManual] = useState(false);
  const [checkedAt, checked] = useState<string>();
  const [failed, fail] = useState(false);
  const selected = useRef<string | null>(null);
  const detailPanel = useRef<HTMLDivElement>(null);
  const scrollRequest = useRef<string | null>(null);
  const queueSeq = useRef(0);
  const [phase, setPhase] = useState<LoadPhase>("LOADING");
  const [projection, setProjection] = useState<AccessProjectionResult | null>(null);
  const [hasNextPage, setHasNextPage] = useState<boolean>(false);
  const [cachedAt, setCachedAt] = useState<string | null>(null);
  const [loadError, setLoadError] = useState<ApiError | null>(null);

  const [selectedRequestId, setSelectedRequestId] = useState<string | null>(null);
  const [selectedItem, setSelectedItem] = useState<AccessRequestProjectionItem | null>(null);
  const [loadingDetail, setLoadingDetail] = useState<boolean>(false);

  const prevTenantRef = useRef<string>(tenantId);
  const detailReqSeqRef = useRef<number>(0);

  useEffect(() => {
    if (prevTenantRef.current !== tenantId) {
      prevTenantRef.current = tenantId;
      search("");
      setSelectedResourceId("ALL");
      setStateFilter("ALL");
      setSelectedRequestId(null);
      setSelectedItem(null);
    }
  }, [tenantId]);

  const resourceOptions = useMemo(() => {
    const base: readonly string[] =
      session.operatorUI ? [] : tenantId === "proj-beta" ? BETA_RESOURCE_IDS : ALPHA_RESOURCE_IDS;
    const seen = new Set<string>(base);
    const extras: string[] = [];
    if (projection) {
      for (const item of projection.items) {
        if (!seen.has(item.resource_id)) {
          seen.add(item.resource_id);
          extras.push(item.resource_id);
        }
      }
    }
    return [...base, ...extras];
  }, [session.operatorUI, tenantId, projection]);

  const loadQueue = useCallback(
    async (opts?: { readonly silent?: boolean; readonly signal?: AbortSignal }) => {
      const seq = ++queueSeq.current;
      if (!tenantId) {
        setProjection(null);
        setPhase("FORBIDDEN");
        return;
      }
      if (!opts?.silent) {
        setPhase("LOADING");
      }
      setLoadError(null);

      const resourceFilter =
        selectedResourceId === "ALL" ? undefined : selectedResourceId;
      const apiFilter: AccessQueueStateFilter = stateFilter;

      try {
        const [projRes, listRes] = await Promise.all([
          readAccessProjection({
            tenantId,
            view: "QUEUE",
            resourceId: resourceFilter,
            stateFilter: apiFilter,
            signal: opts?.signal,
          }),
          listAccessRequests({
            tenantId,
            resourceId: resourceFilter,
            limit: 50,
            signal: opts?.signal,
          }).catch((error: unknown) => {
            // Pagination is optional, but both reads require queue access.
            if (isApiError(error) && (error.httpStatus === 403 || error.code === "FORBIDDEN")) throw error;
            return null;
          }),
        ]);

        if (opts?.signal?.aborted || seq !== queueSeq.current) {
          return;
        }

        const page = projRes.result;
        if (page.view !== "QUEUE" || page.tenant_id !== tenantId ||
            page.resource_id !== (resourceFilter ?? null) || page.state_filter !== apiFilter ||
            !page.items.every(row => row.tenant_id === tenantId &&
              (!resourceFilter || row.resource_id === resourceFilter))) throw Error();
        if (!page.permitted_actions.includes("request.decide")) setManual(false);
        setProjection(page);
        setCachedAt(projRes.result.metadata.observed_at);
        setHasNextPage(Boolean(listRes?.result.next_cursor));
        setPhase("READY");
        announce(`${copy.announcements.loadedPrefix} ${projRes.result.items.length}`);
      } catch (err) {
        if (opts?.signal?.aborted || seq !== queueSeq.current) {
          return;
        }
        if (isApiError(err)) {
          setLoadError(err);
          if (err.code === "FORBIDDEN" || err.httpStatus === 403) {
            detailReqSeqRef.current++;
            selected.current = null;
            setSelectedRequestId(null);
            setSelectedItem(null);
            setLoadingDetail(false);
            setManual(false);
            setProjection(null);
            setCachedAt(null);
            setHasNextPage(false);
            setPhase("FORBIDDEN");
            return;
          }
          if (err.offline || err.code === "NETWORK_OFFLINE") {
            setPhase("OFFLINE_LIMITED");
            return;
          }
        } else {
          setLoadError({
            code: "INVALID_REQUEST",
            retryable: true,
          });
        }
        setPhase("ERROR");
      }
    },
    [
      tenantId,
      selectedResourceId,
      stateFilter,
      announce,
      copy.announcements.loadedPrefix,
    ],
  );

  useEffect(() => {
    selected.current = null;
    detailReqSeqRef.current++;
    setSelectedRequestId(null);
    setSelectedItem(null);
    fail(false);
    setLoadingDetail(false);
    const controller = new AbortController();
    void loadQueue({ signal: controller.signal });
    return () => {
      controller.abort();
    };
  }, [loadQueue]);

  useEffect(() => {
    if (!scrollRequest.current || loadingDetail) return;
    if (failed || selectedItem?.request_id === scrollRequest.current) {
      scrollRequest.current = null;
      detailPanel.current?.scrollIntoView({ block: "start", inline: "nearest" });
    }
  }, [selectedItem, loadingDetail, failed]);

  const loadDetailForRequest = useCallback(
    async (
      requestId: string,
      resourceId?: string,
    ) => {
      const seq = detailReqSeqRef.current + 1;
      detailReqSeqRef.current = seq;

      if (selected.current !== requestId) setSelectedItem(null);
      selected.current = requestId;
      setSelectedRequestId(requestId);
      checked(undefined);
      fail(false);
      setLoadingDetail(true);

      try {
        const res = await readAccessProjection({
          tenantId,
          view: "DETAIL",
          resourceId,
          accessRequestId: requestId,
        });
        if (detailReqSeqRef.current !== seq) {
          return;
        }
        const resolved = res.result.selected;
        if (res.result.view !== "DETAIL" || res.result.tenant_id !== tenantId ||
            !resolved || resolved.request_id !== requestId || resolved.tenant_id !== tenantId ||
            resolved.resource_id !== resourceId || !Number.isSafeInteger(resolved.version) ||
            resolved.version < 1) throw Error();
        checked(res.result.metadata.observed_at);
        setSelectedItem(resolved);
      } catch (err) {
        if (detailReqSeqRef.current !== seq) {
          return;
        }
        setSelectedItem(null);
        fail(true);
        selected.current = null;
        setSelectedRequestId(null);
        if (isApiError(err) && (err.offline || err.code === "NETWORK_OFFLINE")) {
          setPhase("OFFLINE_LIMITED");
        }
      } finally {
        if (detailReqSeqRef.current === seq) {
          setLoadingDetail(false);
        }
      }
    },
    [tenantId],
  );

  const handleRefreshAfterMutation = useCallback(
    async (requestId: string) => {
      if (selected.current !== requestId || selectedItem?.request_id !== requestId) return;
      const currentResource = selectedItem.resource_id;
      await Promise.all([
        loadQueue({ silent: true }),
        loadDetailForRequest(requestId, currentResource),
      ]);
    },
    [loadQueue, loadDetailForRequest, selectedItem?.request_id, selectedItem?.resource_id],
  );

  const handleManualRefresh = () => {
    void loadQueue();
    if (selectedRequestId && selectedItem) {
      void loadDetailForRequest(selectedRequestId, selectedItem?.resource_id);
    }
  };

  const handleResetFilters = () => {
    search("");
    setManual(false);
    setSelectedResourceId("ALL");
    setStateFilter("ALL");
  };

  const isOffline = phase === "OFFLINE_LIMITED";
  const rows = projection?.items ?? [];
  const sectionNames = new Map<string, string>();
  for (const row of rows) {
    const name = appSectionName(row);
    if (name) sectionNames.set(row.resource_id, name);
  }
  const filtered = manual ? rows.filter(row => row.state === "PENDING" &&
    row.allowed_actions.includes("CR-07.request.decide.v1")) : rows;
  const items = filtered.filter(row => [formatApplicantLabel(row.applicant_label, locale),
    appSectionName(row) || formatResourceLabel(row.resource_id, copy), copy.kinds[row.kind],
    copy.states[row.state]].some(label => label.toLowerCase().includes(query.trim().toLowerCase())));
  const owner = tenantId.startsWith("ft-project-") && home.activeProject?.presentation_role === "OWNER";
  const readOnly = phase === "READY" && projection && !projection.permitted_actions.includes("request.decide");
  const counts = projection?.counts;
  const detailOpen = !!selectedRequestId || failed;
  const filterCount = [query.trim(), manual, selectedResourceId !== "ALL", stateFilter !== "ALL"].filter(Boolean).length;
  const isFiltered = filterCount > 0;

  return (
    <section data-s4r6=""
      className="stack-md s4-panel"
      data-testid="decision-queue-view"
      aria-label={copy.title}
      style={{ minWidth: 0, maxWidth: "100%", boxSizing: "border-box" }}
    >
      {/* Header bar */}
      <header hidden={detailOpen} className="card stack-sm" style={{ display:detailOpen ? "none" : undefined, minWidth: 0, boxSizing: "border-box" }}>
        <div className="row-between row-wrap" style={{ gap: "10px", minWidth: 0 }}>
          <div className="stack-xs" style={{ minWidth: 0 }}>
            {session.operatorUI ? <R3Title title={locale === "ru" ? "Заявки на вступление" : copy.title} help={locale === "ru" ? "Откройте карточку, проверьте ответы и доступные решения. После решения обновите статус допуска." : "Open a request to review answers and available decisions. Check admission after deciding."} /> : <h1 style={{ margin: 0, fontSize: "1.25rem", overflowWrap: "anywhere" }}>
              {session.operatorUI && locale === "ru" ? "Заявки на вступление" : copy.title}
            </h1>}
            {phase !== "FORBIDDEN" && !(owner && readOnly) && <p className="text-sm text-muted" style={{ margin: 0 }}>
              {session.operatorUI && locale === "ru" ? "Выберите заявку, чтобы посмотреть анкету и принять решение." : copy.subtitle}
            </p>}
          </div>

          <div className="row-wrap" style={{ gap: "8px" }}>
            {onBack && (
              <button
                type="button"
                className="btn btn-secondary touch-target"
                data-testid="queue-back-btn"
                onClick={onBack}
                style={{ minHeight: "44px" }}
              >
                {copy.backBtn}
              </button>
            )}
            {onOpenEntryControl && (
              <button
                type="button"
                className="btn btn-secondary touch-target"
                data-testid="queue-header-entry-control-btn"
                onClick={onOpenEntryControl}
                style={{ minHeight: "44px" }}
              >
                {copy.openEntryControlBtn}
              </button>
            )}
            <button
              type="button"
              className="btn btn-secondary touch-target"
              data-testid="queue-refresh-btn"
              onClick={handleManualRefresh}
              disabled={phase === "LOADING"}
              style={{ minHeight: "44px" }}
            >
              {copy.refreshBtn}
            </button>
          </div>
        </div>

        <details className="r4-section">
          <summary>{locale === "ru" ? "Фильтры" : "Filters"} · {filterCount}</summary>
          {isFiltered && <button type="button" className="r4-secondary" onClick={handleResetFilters}>
            {copy.list.resetFiltersBtn}</button>}
        <div className="stack-sm" style={{ minWidth: 0 }}>
          <div className="stack-xs" style={{ minWidth: 0, maxWidth: "420px" }}>
            <label className="field-label" htmlFor="queue-resource-select">
              {copy.resourceLabel}
            </label>
            <select
              id="queue-resource-select"
              className="field-select"
              data-testid="queue-resource-select"
              value={selectedResourceId}
              onChange={(e) => {
                setSelectedResourceId(e.target.value);
              }}
              style={{
                width: "100%",
                maxWidth: "100%",
                minHeight: "44px",
                boxSizing: "border-box",
              }}
            >
              <option value="ALL">{copy.resources.allSpaces}</option>
              {resourceOptions.map((resId) => (
                <option key={resId} value={resId}>
                  {sectionNames.get(resId) || formatResourceLabel(resId, copy)}
                </option>
              ))}
            </select>
          </div>

          <div
            className="row-wrap"
            role="group"
            aria-label={copy.filters.groupLabel}
            style={{ gap: "8px", minWidth: 0 }}
          >
            {projection?.permitted_actions.includes("request.decide") && (
              <button type="button" className="btn touch-target" aria-pressed={manual}
                onClick={() => {
                  setStateFilter(manual ? "ALL" : "PENDING");
                  setManual(!manual);
                }}>
                {locale === "ru" ? "Ручное рассмотрение" : "Manual review"}
              </button>
            )}
            {FILTER_TABS.map((tab) => {
              const active = !manual && stateFilter === tab;
              return (
                <button
                  key={tab}
                  type="button"
                  className={
                    active
                      ? "btn btn-primary touch-target"
                      : "btn btn-secondary touch-target"
                  }
                  data-testid={`queue-filter-${tab.toLowerCase()}`}
                  aria-pressed={active}
                  onClick={() => { setManual(false); setStateFilter(tab); }}
                  style={{ minHeight: "44px" }}
                >
                  {copy.filters[tab]}
                </button>
              );
            })}
          </div>
        </div>

        {/* Summary counters */}
        {counts && (phase === "READY" || isOffline) && (
          <div
            className="row-wrap"
            data-testid="queue-counts-bar"
            style={{ gap: "8px", minWidth: 0 }}
          >
            <span className="status-badge status-badge--neutral" data-testid="queue-count-total">
              {copy.counts.total}: {counts.total}
            </span>
            <span className="status-badge status-badge--warn" data-testid="queue-count-pending">
              {copy.counts.pending}: {counts.pending}
            </span>
            <span className="status-badge status-badge--ok" data-testid="queue-count-approved">
              {copy.counts.approved}: {counts.approved}
            </span>
            <span className="status-badge status-badge--danger" data-testid="queue-count-declined">
              {copy.counts.declined}: {counts.declined}
            </span>
          </div>
        )}
        </details>
      </header>

      {/* Offline limited banner */}
      {isOffline && (
        <OfflineLimitedBanner
          cachedAt={cachedAt}
          scopeLabel={
            selectedResourceId === "ALL"
              ? copy.resources.allSpaces
              : sectionNames.get(selectedResourceId) || formatResourceLabel(selectedResourceId, copy)
          }
          onRetry={handleManualRefresh}
          testId="queue-offline-banner"
        />
      )}

      {/* Loading / Forbidden / Error states */}
      {phase === "LOADING" && (
        <LoadingState
          message={copy.list.loadingTitle}
          testId="queue-loading-state"
        />
      )}

      {phase === "FORBIDDEN" && (
        <ErrorState
          code="FORBIDDEN"
          message={copy.list.forbiddenTitle}
          detail={owner ? (locale === "ru"
            ? "У вас нет доступа к просмотру заявок. В старых проектах даже у владельца могут отсутствовать права на просмотр и принятие решений. Количество заявок неизвестно."
            : "You cannot view requests. In older projects, even owners may lack permission to view or decide requests. The number of requests is unknown.")
            : copy.list.forbiddenBody}
          correlationId={owner ? null : loadError?.correlation_id ?? null}
          retryable={false}
          testId="queue-forbidden-state"
        />
      )}

      {phase === "ERROR" && (
        <ErrorState
          code={loadError?.code ?? "INVALID_REQUEST"}
          correlationId={loadError?.correlation_id ?? null}
          retryable={loadError?.retryable ?? true}
          onRetry={handleManualRefresh}
          testId="queue-error-state"
        />
      )}

      {owner && readOnly && (
        <p role="status" className="card">
          {locale === "ru"
            ? "Вы можете просматривать заявки. Для одобрения и отклонения нужно отдельное право, которого у вас в этом проекте нет."
            : "You can view requests. You do not have the separate permission to approve or decline them in this project."}
        </p>
      )}

      {/* Main Queue + Detail Workspace */}
      {(phase === "READY" || (phase === "OFFLINE_LIMITED" && projection !== null)) && (
        <div
          className="queue-grid"
          style={{
            display: "grid",
            gridTemplateColumns: "repeat(auto-fit, minmax(min(280px, 100%), 1fr))",
            gap: "16px",
            alignItems: "start",
            minWidth: 0,
            maxWidth: "100%",
          }}
        >
          {/* Left column: Queue list */}
          <div className="stack-sm" style={{ minWidth: 0, display: detailOpen ? "none" : undefined }}>
            <h2 style={{ margin: 0, fontSize: "1rem" }}>{copy.list.sectionTitle}</h2>

            {session.operatorUI && <div className="s4-controls">
              <input type="search" className="field-input" autoComplete="off" value={query}
                aria-label={locale === "ru" ? "Поиск в заявках" : "Search requests"}
                placeholder={locale === "ru" ? "Заявитель, раздел или статус" : "Applicant, section or state"}
                onChange={e => search(e.target.value)} />
              <small role="status">{locale === "ru" ? "В загруженном списке" : "In loaded results"} · {items.length} / {filtered.length}</small>
            </div>}
            {items.length === 0 ? (
              <EmptyState
                title={copy.list.emptyTitle}
                message={
                  isFiltered ? copy.list.emptyFilteredBody : copy.list.emptyAllBody
                }
                actionLabel={isFiltered ? copy.list.resetFiltersBtn : undefined}
                onAction={isFiltered ? handleResetFilters : undefined}
                actionTestId="queue-reset-filters-btn"
                testId="queue-empty-state"
              />
            ) : (
              <div className="s4r6-list r6-list" data-testid="queue-items-list" style={{ minWidth: 0 }}>
                {items.map((item) => {
                  const isSelected = selectedRequestId === item.request_id;
                  return (
                    <article
                      key={item.request_id}
                      className="card queue-card stack-xs"
                      data-testid={`queue-item-${item.request_id}`}
                      style={{
                        minWidth: 0,
                        maxWidth: "100%",
                        boxSizing: "border-box",
                        border: isSelected
                          ? "2px solid var(--accent, #2563EB)"
                          : undefined,
                      }}
                    >
                      <div
                        className="row-between row-wrap"
                        style={{ gap: "8px", minWidth: 0 }}
                      >
                        <div style={{ minWidth: 0 }}>
                          <h3
                            style={{
                              margin: 0,
                              fontSize: "1rem",
                              overflowWrap: "anywhere",
                            }}
                          >
                            {formatApplicantLabel(item.applicant_label, locale)}
                          </h3>
                          <p
                            className="text-xs text-muted"
                            style={{ margin: "2px 0 0", overflowWrap: "anywhere" }}
                          >
                            {appSectionName(item) || formatResourceLabel(item.resource_id, copy)} ·{" "}
                            {copy.kinds[item.kind]}
                          </p>
                        </div>

                        <div className="row-wrap" style={{ gap: "6px" }}>
                          <StatusBadge
                            tone={requestStateTone(item.state)}
                            label={copy.states[item.state]}
                          />
                          {isSelected && (
                            <StatusBadge
                              tone="info"
                              label={copy.list.selectedBadge}
                            />
                          )}
                        </div>
                      </div>

                      <details>
                        <summary>{locale === "ru" ? "Сведения о допуске" : "Admission details"}</summary>
                      <div className="row-wrap" style={{ gap: "6px" }}>
                        <StatusBadge
                          tone={
                            item.operation
                              ? linkedOperationTone(item.operation.state)
                              : "neutral"
                          }
                          label={`${copy.detail.axisLinkedOperation}: ${
                            item.operation
                              ? copy.operationStates[item.operation.state]
                              : copy.operationStates.NONE
                          }`}
                        />
                        {!appSectionName(item) && <StatusBadge
                          tone={telegramObservationTone(item.telegram_observation)}
                          label={copy.telegramObservations[item.telegram_observation]}
                        />}
                      </div>

                      </details>
                      <div
                        className="row-between row-wrap"
                        style={{ gap: "8px", alignItems: "center", minWidth: 0 }}
                      >
                        <span className="text-xs text-muted">
                          {copy.list.updatedLabel}: {formatUtcDateTime(item.updated_at)}
                        </span>

                        <button
                          type="button"
                          className={
                            isSelected
                              ? "btn btn-primary touch-target"
                              : "btn btn-secondary touch-target"
                          }
                          data-testid={`queue-open-${item.request_id}`}
                          aria-pressed={isSelected}
                          onClick={() => {
                            scrollRequest.current = item.request_id;
                            detailPanel.current?.scrollIntoView({ block: "start", inline: "nearest" });
                            void loadDetailForRequest(
                              item.request_id,
                              item.resource_id,
                            );
                          }}
                          style={{ minHeight: "44px" }}
                        >
                          {copy.list.openDetailBtn}
                        </button>
                      </div>
                    </article>
                  );
                })}

                {hasNextPage && (
                  <p className="text-xs text-muted" style={{ margin: 0 }}>
                    {copy.list.morePagesHint}
                  </p>
                )}
              </div>
            )}
          </div>

          {/* Right column: Detail card */}
          <div ref={detailPanel} data-r4-level={detailOpen ? "request" : undefined}
            style={{ display: detailOpen ? "block" : "none", minWidth: 0, scrollMarginTop: 12 }}>
            {detailOpen && <button type="button" className="r4-back" data-r4-back onClick={() => {
              detailReqSeqRef.current++;
              selected.current = null;
              scrollRequest.current = null;
              setSelectedRequestId(null);
              setSelectedItem(null);
              setLoadingDetail(false);
              fail(false);
            }}>{locale === "ru" ? "К очереди" : "Back to queue"}</button>}
            {loadingDetail && !selectedItem && <p role="status">{copy.detail.loadingDetail}</p>}
            {failed && <p role="alert">{locale === "ru"
              ? "Не удалось проверить заявку. Выберите её снова." : "Could not verify the request. Select it again."}</p>}
            {selectedItem ? (
              <AccessRequestDetailCard
                key={selectedItem.request_id}
                checkedAt={checkedAt}
                tenantId={tenantId}
                item={selectedItem}
                loadingDetail={loadingDetail}
                offline={isOffline || loadingDetail}
                onMutated={handleRefreshAfterMutation}
                onReloadLatest={handleRefreshAfterMutation}
                onOpenEntryControl={onOpenEntryControl}
              />
            ) : !loadingDetail && !failed && (
              <div
                className="card stack-xs"
                data-testid="queue-detail-placeholder"
                style={{ minWidth: 0, boxSizing: "border-box" }}
              >
                <h2 style={{ margin: 0, fontSize: "1rem" }}>
                  {copy.detail.selectPromptTitle}
                </h2>
                <p className="text-sm text-muted" style={{ margin: 0 }}>
                  {copy.detail.selectPromptBody}
                </p>
              </div>
            )}
          </div>
        </div>
      )}
    </section>
  );
}

export default DecisionQueueView;
