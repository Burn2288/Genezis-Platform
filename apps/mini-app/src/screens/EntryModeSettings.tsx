import { useEffect, useRef, useState } from "react";
import { callContract, newIdempotencyKey, newRequestId } from "../api/client";
import type { EntryMode, EntryProjectionResult } from "../api/entry";
import { confirmDevice, prepareDevice, proveDevice } from "../api/ftConnection";
import { useI18n } from "../i18n";
import { useSession } from "../state/sessionContext";

const command = "CR-01.resource.update.v1";
const version = (n: number) => Number.isSafeInteger(n) && n > 0;
type Props = { data: EntryProjectionResult; refresh: () => void; disabled?: boolean };

export function EntryModeSettings({ data, refresh, disabled }: Props) {
  const { subjectId, sessionId, operatorUI } = useSession();
  const { locale, formatUtcDateTime } = useI18n();
  const en = locale === "en";
  const t = (ru: string, english: string) => en ? english : ru;
  const settings = data.entry_settings;
  const check = settings?.observation;
  const [expired, expire] = useState<typeof check>();
  useEffect(() => {
    if (!check) return;
    const timer = window.setTimeout(() => expire(check), (check.expires_at - check.server_time) * 1000);
    return () => window.clearTimeout(timer);
  }, [check]);
  if (!settings) return null;
  const resource = data.resource;
  if (!check || expired === check || check.resource_id !== resource.resource_id ||
      check.resource_id !== data.metadata.resource_id || resource.tenant_id !== data.metadata.tenant_id ||
      ![check.observed_at, check.server_time, check.expires_at].every(Number.isSafeInteger) ||
      check.observed_at > check.server_time || check.server_time >= check.expires_at) {
    return <div role="status">
      <p>{t("Для этой группы нет действующей проверки. Повторно проверьте права бота и обновите сведения.",
        "No current check for this group. Verify bot permissions again and refresh.")}</p>
      <button type="button" disabled={disabled} onClick={refresh}>{t("Обновить сведения", "Refresh saved results")}</button>
    </div>;
  }
  const status = (value: boolean | string) => value === true || value === "TRUE" ? t("Да", "Yes")
    : value === false || value === "FALSE" ? t("Нет", "No") : t("Не подтверждено", "Unconfirmed");
  const date = (seconds: number) => formatUtcDateTime(new Date(seconds * 1000).toISOString());
  const blockers: Record<string, string> = {
    SUPERGROUP: t("Нужна супергруппа.", "A supergroup is required."),
    ADMIN: t("Нужны права администратора.", "Administrator rights are required."),
    INVITE: t("Разрешите боту приглашать участников.", "Allow the bot to invite members."),
    DEGRADED: t("Защита группы работает с ограничениями.", "Group protection is degraded."),
    GUARD_CAPABLE: t("Возможности защитного бота не подтверждены.", "Guard capabilities are unconfirmed."),
    GUARD_ASSIGNED: t("Назначение защитного бота не подтверждено.", "Guard assignment is unconfirmed."),
  };
  const reasons: Record<string, string> = {
    COMMUNITY: t("Сначала завершите настройку сообщества.", "Complete community setup first."),
    RULES: t("Сначала опубликуйте правила сообщества.", "Publish the community rules first."),
    SPACES: t("Сначала опубликуйте набор начальных пространств.", "Publish the initial spaces first."),
    POLICY: t("Текущая редакция политики недоступна.", "The current policy revision is unavailable."),
  };
  const config = settings.configure;
  return <div className="stack-sm">
    {settings.draft_ttl_seconds === 604800 && <p>{t(
      "На оформление даётся 7 дней. Сохранение черновика заново отсчитывает 7 дней. Срок назначает сервер.",
      "Applications expire after 7 days. Saving a draft restarts the 7-day period. The server sets the deadline.",
    )}</p>}
    <strong>{t("Права бота в выбранной группе", "Bot permissions in the selected group")}</strong>
    <p>{t("Последняя серверная проверка", "Last server check")} · {date(check.observed_at)}.
      {" "}{t("Действует до", "Valid until")} {date(check.expires_at)}.</p>
    <ul>
      <li>{t("Администратор", "Administrator")} — {status(resource.bot_is_admin)}</li>
      <li>{t("Приглашение участников", "Invite members")} — {status(resource.can_invite_users)}</li>
      <li>{t("Ограничение участников", "Restrict members")} — {status(resource.can_restrict_members)}</li>
      <li>{t("Защитный бот назначен", "Guard assigned")} — {status(resource.guard_assigned)}</li>
    </ul>
    {!settings.strict_available && <div>
      <strong>{t("Строгий режим недоступен", "Strict entry unavailable")}</strong>
      <ul>{settings.strict_blockers?.map(code => <li key={code}>{blockers[code] ??
        t("Требуется повторная проверка.", "Verify permissions again.")}</li>)}</ul>
    </div>}
    {settings.blocked || !config || !operatorUI || !subjectId ||
      !version(config.resource_version) || !version(config.expected_policy_revision) ||
      !Array.isArray(config.initial_space_ids) || !config.name?.trim()
      ? <p>{reasons[settings.blocked ?? ""] ?? t("Доступен только просмотр.", "View only.")}</p>
      : <Editor key={JSON.stringify([sessionId, subjectId, data.metadata.tenant_id,
          data.metadata.resource_id, config.resource_version, config.expected_policy_revision])}
          data={data} subject={subjectId} refresh={refresh} disabled={disabled} />}
  </div>;
}

function Editor({ data, subject, refresh, disabled }: Props & { subject: string }) {
  const en = useI18n().locale === "en";
  const t = (ru: string, english: string) => en ? english : ru;
  const { tenant_id, resource_id } = data.metadata;
  const config = data.entry_settings!.configure!;
  const live = useRef(false);
  const running = useRef(false);
  const [busy, wait] = useState(false);
  const [error, report] = useState("");
  const [blocked, block] = useState(false);
  const [pending, review] = useState<{
    request: ReturnType<typeof build>; challenge: Awaited<ReturnType<typeof confirmDevice>>;
  }>();
  useEffect(() => {
    live.current = true;
    return () => { live.current = false; };
  }, []);
  function build(entry_mode: EntryMode) {
    return {
      request_id: newRequestId("entry-mode"), idempotency_key: newIdempotencyKey("entry-mode"),
      expected_version: config.resource_version, scope: { kind: "TENANT", tenant_id },
      input: { intent: "CONFIGURE", resource_id, name: config.name, entry_mode,
        initial_space_ids: config.initial_space_ids, expected_policy_revision: config.expected_policy_revision },
    };
  }
  async function save(mode: EntryMode) {
    if (disabled || running.current || blocked || mode === data.policy?.mode ||
        (mode === "STRICT" && data.entry_settings?.strict_available !== true)) return;
    running.current = true;
    wait(true);
    report("");
    let sent = false;
    try {
      if (!pending) {
        const request = build(mode);
        const device = await prepareDevice(subject, tenant_id);
        if (!live.current) return;
        const challenge = await confirmDevice(device, command, request);
        if (challenge.enrolling) throw Error();
        if (live.current) review({ request, challenge });
        return;
      }
      const { request, challenge } = pending;
      review(undefined);
      if (request.input.entry_mode !== mode || Date.now() >= challenge.expires) throw Error();
      const proof = await proveDevice(challenge.device, command, request, challenge.challenge,
        challenge.expires, () => live.current);
      if (!live.current || Date.now() >= challenge.expires) throw Error();
      sent = true;
      const response = await callContract<Record<string, unknown>>(command,
        { ...request, security_references: { proof_id: proof } }, { mutation: true });
      const result = response.result;
      if (response.request_id !== request.request_id || result.intent !== "CONFIGURE" ||
          result.id !== resource_id || result.version !== request.expected_version + 1 ||
          result.entry_policy_revision !== config.expected_policy_revision + 1) throw Error();
      if (live.current) refresh();
    } catch {
      if (!live.current) return;
      block(sent);
      report(sent ? t("Изменение не подтверждено. Обновите данные перед повтором.",
        "Change unconfirmed. Refresh before retrying.") :
        t("Не удалось подтвердить действие. Проверьте устройство и актуальность настроек.",
          "Could not confirm. Check the registered device and current settings."));
    } finally {
      running.current = false;
      if (live.current) wait(false);
    }
  }
  return <fieldset disabled={busy || disabled}>
    <legend>{t("Режим для новых попыток", "Mode for new attempts")}</legend>
    {blocked ? <button type="button" onClick={refresh}>{t("Обновить", "Refresh")}</button>
    : pending ? <>
      <p>{config.name} · {pending.request.input.entry_mode === "STRICT" ? t("Строгий", "Strict") : t("Гибкий", "Flexible")}</p>
      <p>{t("Начатые попытки сохранят прежний режим.", "Existing attempts keep their previous mode.")}</p>
      <button type="button" onClick={() => void save(pending.request.input.entry_mode)}>
        {t("Подтвердить на устройстве", "Confirm on device")}</button>
      <button type="button" onClick={() => review(undefined)}>{t("Отмена", "Cancel")}</button>
    </> : <>
      <button type="button" disabled={data.policy?.mode === "STRICT" || !data.entry_settings?.strict_available}
        onClick={() => void save("STRICT")}>{t("Выбрать строгий", "Choose strict")}</button>
      <button type="button" disabled={data.policy?.mode === "FLEXIBLE"}
        onClick={() => void save("FLEXIBLE")}>{t("Выбрать гибкий", "Choose flexible")}</button>
    </>}
    {error && <p role="alert">{error}</p>}
  </fieldset>;
}
