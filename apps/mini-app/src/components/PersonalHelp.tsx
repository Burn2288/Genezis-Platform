import { R7FAQLink } from "./R7Support";
import { R3Title } from "./R3";
import { useI18n } from "../i18n";

type SupportZone = { label: string; timeZone: string; offset: number };

function fixedZone(value: unknown): SupportZone | undefined {
  if (value === "UTC") return { label: "UTC", timeZone: "UTC", offset: 0 };
  if (typeof value !== "string") return;
  const match = /^UTC([+-])(\d{2}):(00|15|30|45)$/.exec(value);
  if (!match) return;
  const offset = (match[1] === "-" ? -1 : 1) * (Number(match[2]) * 60 + Number(match[3]));
  if (offset >= -720 && offset <= 840) return { label: value, timeZone: "UTC", offset };
}

export function supportZone(personal?: string, platform?: string): SupportZone {
  if (personal) {
    const fixed = fixedZone(personal);
    if (fixed) return fixed;
    try {
      const timeZone = new Intl.DateTimeFormat("en", { timeZone: personal }).resolvedOptions().timeZone;
      return { label: timeZone, timeZone, offset: 0 };
    } catch { /* Unsupported personal zone. Keep the saved setting intact. */ }
  }
  return fixedZone(platform) ?? { label: "UTC", timeZone: "UTC", offset: 0 };
}

export function formatSupportTime(value: string | number, locale: "ru" | "en", zone: SupportZone) {
  const instant = typeof value === "number" ? value * 1000 : Date.parse(value);
  const display = new Date(instant + zone.offset * 60000);
  if (!Number.isFinite(display.getTime())) return "";
  const text = display.toLocaleString(locale === "en" ? "en-US" : "ru-RU", {
    dateStyle: "short", timeStyle: "short", timeZone: zone.timeZone,
  });
  return `${text} · ${zone.label}`;
}

const topics = {
  en: [
    [
      "How do I add a group?",
      "Open your project and activate it if needed. In the group and bot setup form, enter the group name and confirm registration. Moving to the next step alone won’t connect the group.",
    ],
    [
      "How do I connect a bot?",
      "Open group and bot setup in your project. Check the mode before entering anything. In test mode use synthetic values only. In live mode expand the instructions below the form.",
    ],
    [
      "What permissions does the bot need?",
      "Make the bot a group admin in Telegram. In your project, verify its permissions and activate the link. If verification fails, check that you selected the right group and bot.",
    ],
    [
      "Why isn’t the bot replying?",
      "Check that the bot is connected and can send messages in the group. Under Commands, enable the saved command and try it in the same Telegram group.",
    ],
    [
      "How do I confirm an action?",
      "In the test project, request confirmation. Link your device the first time you connect. Check the project and group names, then confirm the action. Use the same device next time.",
    ],
    [
      "How do I keep my account safe?",
      "Never share bot tokens or confirmation codes in chats or support requests. If someone else has your token, revoke it immediately in Telegram.",
    ],
  ],
  ru: [
    [
      "Как добавить группу?",
      "Откройте проект и при необходимости активируйте его. В разделе «Подключение группы и бота» введите название группы и подтвердите регистрацию. Переход к следующему шагу сам по себе группу не подключает.",
    ],
    [
      "Как подключить бота?",
      "Откройте «Группа и бот» в проекте. Сначала проверьте режим. В тестовом режиме используйте только синтетические значения. Для реального подключения раскройте инструкцию под формой.",
    ],
    [
      "Какие права нужны боту?",
      "Назначьте бота администратором группы в Telegram. В проекте проверьте права бота и активируйте привязку. Если проверка не проходит, убедитесь, что выбрали нужную группу и бота.",
    ],
    [
      "Почему нет ответа на сообщение?",
      "Проверьте подключение бота и возможность отправлять сообщения в группе. В разделе «Команды» включите сохранённую команду и отправьте её в той же группе Telegram.",
    ],
    [
      "Как подтвердить действие?",
      "В тестовом проекте нажмите «Запросить подтверждение». При первом подключении привяжите устройство. Проверьте название проекта и группы, затем подтвердите действие. В следующий раз откройте проект на том же устройстве.",
    ],
    [
      "Как защитить доступ?",
      "Не отправляйте токен бота и коды подтверждения в чат или в обращение. Если токен стал известен другим, сразу отзовите его в Telegram.",
    ],
  ],
};

function validEmail(value: unknown): value is string {
  if (typeof value !== "string" || value.length > 254) return false;
  const [local, domain, extra] = value.split("@");
  return !!local && !!domain && extra === undefined &&
    /^[A-Za-z0-9._+-]{1,64}$/.test(local) && !local.includes("..") &&
    !local.startsWith(".") && !local.endsWith(".") && domain.includes(".") &&
    domain.split(".").every(part => /^[A-Za-z0-9-]{1,63}$/.test(part) &&
      !part.startsWith("-") && !part.endsWith("-"));
}

function SupportContacts({ contacts }: { contacts?: unknown }) {
  const en = useI18n().locale === "en";
  if (!contacts || typeof contacts !== "object") return null;
  const email = "support_email" in contacts ? contacts.support_email : null;
  const handle = "support_handle" in contacts ? contacts.support_handle : null;
  const address = validEmail(email) ? email : null;
  const username = typeof handle === "string" && /^@[a-zA-Z][a-zA-Z0-9_]{4,31}$/.test(handle)
    ? handle : null;
  if (!address && !username) return null;
  return (
    <section className="at-box" data-testid="support-contacts" style={{ overflowWrap: "anywhere" }}>
      <h2>{en ? "Support contacts" : "Контакты поддержки"}</h2>
      {address && <p>{en ? "Email" : "Почта"} · <a href={`mailto:${address}`}>{address}</a></p>}
      {username && <p>Telegram · <bdi>{username}</bdi></p>}
      <p>{en ? "Never send passwords, bot tokens or verification codes."
        : "Не отправляйте пароли, токены ботов и коды подтверждения."}</p>
    </section>
  );
}

export function PersonalHelp({
  openProjects,
  contacts,
  userTimezone,
  defaultTimezone,
  retry,
}: {
  openProjects: () => void;
  retry?: () => void;
  contacts?: unknown;
  userTimezone?: string;
  defaultTimezone?: string;
}) {
  const en = useI18n().locale === "en";
  return (
    <div data-r7-help="" className="r6-stack">
      <R3Title title={en ? "Support" : "Поддержка"} help={en ? "Select a project for tickets. Frequently asked questions are available below." : "Выберите проект для работы с обращениями. Ниже доступны ответы на частые вопросы."} />
      <section className="at-box">
        <div className="r7-s4-bar">
          <h2>{en ? "How can we help?" : "Чем помочь?"}</h2>
          <R7FAQLink en={en}/>
        </div>
        <p role="status">
          {retry
            ? en
              ? "Couldn’t load support requests. Try again."
              : "Не удалось загрузить обращения. Попробуйте ещё раз."
            : en
              ? "To create a ticket, select a project with support access. Your ticket history is available there."
              : "Чтобы создать обращение, выберите проект с доступной поддержкой. Там же находится история обращений."}
        </p>
        <div className="r6-actions">
        {retry && (
          <button onClick={retry}>
            {en ? "Try again" : "Повторить попытку"}
          </button>
        )}
        <button type="button" className="r6-primary" onClick={openProjects}>
          {en ? "Go to projects" : "К проектам"}
        </button>
        </div>
      </section>
      <ProjectFAQ contacts={contacts} zone={supportZone(userTimezone, defaultTimezone)} />
    </div>
  );
}

export function ProjectFAQ({ contacts, zone }: { contacts?: unknown; zone: SupportZone }) {
  const { locale } = useI18n();
  return (
    <>
      <SupportContacts contacts={contacts} />
      <section className="at-box r6-faq">
        <h2 data-r7-faq="" tabIndex={-1}>
          {locale === "en" ? "Frequently asked questions" : "Частые вопросы"}
        </h2>
        <details>
          <summary style={{ minHeight: 48, paddingBlock: 12, cursor: "pointer" }}>
            {locale === "en" ? "Which time zone is used?" : "В каком часовом поясе указано время?"}
          </summary>
          <p>{locale === "en" ? "Ticket dates and the next opening use" : "Даты обращений и ближайшее открытие показаны в зоне"}{" "}
            <bdi>{zone.label}</bdi>. {locale === "en" ? "The schedule shows its own time zone."
              : "Часовой пояс графика указан рядом с ним."}</p>
        </details>
        {topics[locale].map(([question, answer]) => (
          <details key={question}>
            <summary
              style={{ minHeight: 48, paddingBlock: 12, cursor: "pointer" }}
            >
              {question}
            </summary>
            <p>{answer}</p>
          </details>
        ))}
      </section>
    </>
  );
}
