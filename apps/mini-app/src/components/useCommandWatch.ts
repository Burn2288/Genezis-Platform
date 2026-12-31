import { useLayoutEffect, useRef, useState } from "react";
import { ExternalEffectsDisabled, OnceQueueConflict } from "../api/ftRequest";
import { useI18n } from "../i18n";
import { commands, noticeMessage, pollGroup, type Target } from "../api/ftCommands";
import { onMiniAppDeactivated } from "../bridge/telegram";

type View = Awaited<ReturnType<typeof commands>>;
const interval = 5000;
const uncertain =
  "Результат проверки неизвестен. Наблюдение остановлено. Обновите журнал перед новым запуском.";
const interrupted = new Set<string>();
const owners = new Set<string>();

// Keep a single lease for the whole run, including any last request already
// accepted by the worker. A transport cancellation cannot undo a Telegram send.
async function exclusive(bot: string, work: () => Promise<void>) {
  if (owners.has(bot)) return false;
  owners.add(bot);
  try {
    if (navigator.locks)
      return await navigator.locks.request(
        "ft-watch:" + bot,
        { ifAvailable: true },
        async (lock) => {
          if (!lock) return false;
          await work();
          return true;
        },
      );
    await work();
    return true;
  } finally {
    owners.delete(bot);
  }
}

export function commandListDenied(ru: boolean) {
  return ru
    ? "Не удалось открыть список команд. Возможно, пора обновить права бота. Вернитесь в «Группа и бот», повторно проверьте права и обновите список команд."
    : "Could not open the command list. The bot’s permissions may need a fresh check. Return to Group and bot, check permissions again, then refresh the command list.";
}

export function useCommandWatch(
  target: Target,
  bot: string,
  scope: string,
  setView: (v: View) => void,
) {
  const { locale } = useI18n();
  const key = JSON.stringify([scope, target]);
  const [running, setRunning] = useState(false);
  const [message, report] = useState(() =>
    interrupted.has(key) ? uncertain : "",
  );
  const [needsRefresh, requireRefresh] = useState(() => interrupted.has(key));
  const active = useRef<AbortController | null>(null);
  const mounted = useRef(false);
  const [stopping, setStopping] = useState(false);
  function stop() {
    if (active.current && mounted.current) setStopping(true);
    active.current?.abort();
  }
  useLayoutEffect(() => {
    mounted.current = true;
    function visibility() {
      if (document.hidden) stop();
    }
    const detach = onMiniAppDeactivated(stop);
    window.addEventListener("pagehide", stop);
    document.addEventListener("visibilitychange", visibility);
    return () => {
      mounted.current = false;
      stop();
      detach();
      window.removeEventListener("pagehide", stop);
      document.removeEventListener("visibilitychange", visibility);
    };
  }, []);
  function refreshed() {
    interrupted.delete(key);
    requireRefresh(false);
    report("");
  }
  async function start(once = false) {
    if (active.current || document.hidden || needsRefresh) return;
    const run = new AbortController();
    active.current = run;
    setStopping(false);
    setRunning(true);
    report("");
    const visible = () =>
      mounted.current && !run.signal.aborted && !document.hidden;
    const warn = (reason: string) => {
      interrupted.add(key);
      if (mounted.current) {
        requireRefresh(true);
        report(reason);
      }
    };
    let readingList = false;
    try {
      const acquired = await exclusive(bot, async () => {
        function delay(ms: number) {
          return new Promise<void>((resolve) => {
            const done = () => {
              window.clearTimeout(timer);
              run.signal.removeEventListener("abort", done);
              resolve();
            };
            const timer = window.setTimeout(done, ms);
            run.signal.addEventListener("abort", done, { once: true });
          });
        }
        let lastRead = 0;
        async function read() {
          readingList = true;
          const next = await commands(
            target,
            { op: "list" },
            undefined,
            run.signal,
          );
          if (!visible()) return false;
          readingList = false;
          setView(next);
          lastRead = Date.now();
          if (once || next.catalog?.items.some(x=>x.enabled) || next.commands.some((r) => r.enabled)) return true;
          report("Наблюдение остановлено. Нет включённых команд.");
          return false;
        }
        if (!visible() || !(await read())) return;
        while (visible()) {
          interrupted.add(key);
          let status;
          try {
            status = await pollGroup(target);
          } catch (e) {
            if (e instanceof ExternalEffectsDisabled) {
              interrupted.delete(key);
              if (mounted.current)
                report("На стенде отправка в Telegram выключена. Журнал доступен.");
              return;
            }
            // Earlier FT contracts reject the operation before dispatch.
            // Keep the journal usable without resending the worker request.
            if (
              !(e instanceof Error) ||
              !["400", "404", "405"].includes(e.message)
            )
              throw e;
            interrupted.delete(key);
            if (!visible()) return;
            if (once) {
              report(locale === "ru" ? "Сервер не принял запрос." : "The server rejected this request.");
              return;
            }
            report(
              "Сервер не принял запуск бота. Обновляется только журнал каждые 15 секунд.",
            );
            while (visible()) {
              await delay(15000);
              if (!visible() || !(await read())) return;
            }
            return;
          }
          if (!visible()) {
            warn(uncertain);
            return;
          }
          if (status === "FT_COMMAND_DISABLED") {
            interrupted.delete(key);
            await read();
            if (visible()) report(locale === "ru"
              ? "Команда отключена. Вызов записан в историю, бот не отправлял ответ."
              : "Command disabled. The call was logged and the bot sent no reply.");
            return;
          }
          if (status === "FT_NOTICE_UNKNOWN") {
            warn(noticeMessage(status, locale === "ru"));
            return;
          }
          if (status === "FT_NOTICE_SENT") {
            report(noticeMessage(status, locale === "ru"));
          }
          if (status === "FT_COMMAND_UNKNOWN") {
            warn(
              "Доставка не подтверждена. Наблюдение остановлено. Проверьте журнал и группу.",
            );
            await read();
            return;
          }
          if (status !== "FT_COMMAND_SENT") interrupted.delete(key);
          if (once) {
            const ru = locale === "ru";
            if (status === "NO_PROVIDER_UPDATE") report(ru ? "Новых событий нет." : "No new updates.");
            else if (status === "MEMBERSHIP_OBSERVED") {
              report(ru
                ? "Изменение состава группы учтено. Для следующего события снова нажмите «Обработать одно обновление»."
                : "Group membership change recorded. Select “Process one update” again for the next event.");
            } else if (status === "FT_COMMAND_SENT") {
              report(ru ? "Выполнение команды подтверждено." : "Command execution confirmed.");
              await read();
            } else if (status !== "FT_NOTICE_SENT") {
              report(ru ? "Обновление обработано без подтверждённой отправки." : "Update processed without a confirmed send.");
            }
            interrupted.delete(key);
            return;
          }
          if (status === "FT_COMMAND_SENT" || Date.now() - lastRead >= 15000) {
            if (!(await read())) return;
          }
          interrupted.delete(key);
          await delay(interval);
        }
      });
      if (!acquired && mounted.current)
        report(
          "Этот бот уже проверяется. Остановите наблюдение в другом окне.",
        );
    } catch (e) {
      const code = e instanceof Error ? e.message : "";
      if (once && e instanceof OnceQueueConflict && (interrupted.has(key) || visible())) {
        const ru = locale === "ru";
        const reason = e.code === "FT_ONCE_OTHER_UPDATE"
          ? (ru ? "Перед командой в очереди другое событие." : "Another update is ahead of the command.")
          : (ru ? "В очереди нет нужного вызова команды." : "The requested command is absent from the queue.");
        warn(reason + (ru
          ? " Бот ничего не отправил. Не повторяйте команду и не пропускайте события."
          : " The bot sent nothing. Do not resend the command or skip updates."));
        return;
      }
      if (readingList && code === "403" && (interrupted.has(key) || visible())) {
        warn(commandListDenied(locale === "ru"));
        return;
      }
      if (interrupted.has(key) || visible())
        warn(
          code === "400" || code === "404" || code === "405"
            ? "Сервер не принял запрос наблюдения. Проверьте доступность этой функции и обновите журнал."
            : code === "409"
              ? (locale === "ru"
                  ? "Возможен конфликт обработки. Проверьте журнал. Если правило опубликовано, откройте раздел «Правила»."
                  : "There may be a processing conflict. Check the log. If a rule is published, open Rules.")
              : code === "403"
                ? "Доступ не подтверждён. Откройте проект заново."
                : uncertain,
        );
    } finally {
      active.current = null;
      if (mounted.current) setRunning(false);
    }
  }
  return {
    start,
    stop,
    running,
    stopping,
    message,
    needsRefresh,
    refreshed,
    active,
  };
}
