import { useI18n } from "../i18n";

const topics = {
  en: [
    [
      "How do I add a group?",
      "Open your project and activate it if needed. In the group and bot setup form, enter the group name and confirm registration. Moving to the next step alone won’t connect the group.",
    ],
    [
      "How do I connect a bot?",
      "Create a bot with @BotFather in Telegram. Enter its token in the project’s connection form and prepare the bot link. Add the same bot to your group.",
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
      "Never share bot tokens or confirmation codes in chats or support requests. If someone else has your token, revoke it in @BotFather and reconnect the bot with a new token.",
    ],
  ],
  ru: [
    [
      "Как добавить группу?",
      "Откройте проект и при необходимости активируйте его. В разделе «Подключение группы и бота» введите название группы и подтвердите регистрацию. Переход к следующему шагу сам по себе группу не подключает.",
    ],
    [
      "Как подключить бота?",
      "Создайте бота в Telegram через @BotFather. В проекте передайте токен в форме подключения и подготовьте привязку. Добавьте этого же бота в группу.",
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
      "Не отправляйте токен бота и коды подтверждения в чат или в обращение. Если токен стал известен другим, отзовите его в @BotFather и подключите бота с новым токеном.",
    ],
  ],
};

export function PersonalHelp({
  openProjects,
  retry,
}: {
  openProjects: () => void;
  retry?: () => void;
}) {
  const en = useI18n().locale === "en";
  return (
    <>
      <h1>{en ? "Support" : "Поддержка"}</h1>
      <section className="at-box">
        <h2>{en ? "Support requests" : "Обращения"}</h2>
        <p role="status">
          {retry
            ? en
              ? "Couldn’t load support requests. Try again."
              : "Не удалось загрузить обращения. Попробуйте ещё раз."
            : en
              ? "You can’t submit requests or view your support history in this workspace right now."
              : "В этом пространстве отправка обращений и просмотр истории сейчас недоступны."}
        </p>
        {retry && (
          <button onClick={retry}>
            {en ? "Try again" : "Повторить попытку"}
          </button>
        )}
      </section>
      <ProjectFAQ />
      <button onClick={openProjects}>
        {en ? "Go to projects" : "К проектам"}
      </button>
    </>
  );
}

export function ProjectFAQ() {
  const { locale } = useI18n();
  return (
    <section className="at-box">
      <h2>
        {locale === "en" ? "Frequently asked questions" : "Частые вопросы"}
      </h2>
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
  );
}
