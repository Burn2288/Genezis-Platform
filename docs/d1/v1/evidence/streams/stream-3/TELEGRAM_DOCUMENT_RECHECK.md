# Повторная проверка источников Telegram

Дата 28.11.2026. Закреплённый пакет аудитора — `a8b1f89bfbce7140a2756491eb2502afc7f1e106`. Черновик результата — [07_TELEGRAM_CAPABILITIES.md](../../../07_TELEGRAM_CAPABILITIES.md). Повторно проверены TG-01…TG-14. Отдельно зафиксированы выводы из контракта и будущие стендовые проверки.

| Свидетельство | Результат чтения |
| --- | --- |
| [Bot API changelog](https://core.telegram.org/bots/api-changelog) | Срез 10.5 от 22.11.2026. Блок Join Request Queries у 10.1 от 11.06.2026. |
| [Bot API](https://core.telegram.org/bots/api) | Проверены ChatJoinRequest, User, ChatFullInfo, Update, getChatMember, sendChatJoinRequestWebApp и answerChatJoinRequestQuery. Guard query и обычная заявка различаются. Окно 10 секунд относится к первичному действию. |
| [Telegram Mini Apps](https://core.telegram.org/bots/webapps) | Сравнены guard и direct link, launch identifiers, проверка подписи и актуальность auth_date. |
| [Права](https://core.telegram.org/api/rights), [форумы](https://core.telegram.org/api/forum), [приглашения](https://core.telegram.org/api/invites), [обсуждение](https://core.telegram.org/api/discussion) | Проверены типы прав и область темы, заявки, отличие linked discussion от канала и настройка членства для комментария. |
| [Ошибки отправки](https://core.telegram.org/method/messages.sendMessage), [история](https://core.telegram.org/method/messages.getHistory), [FAQ ботов](https://core.telegram.org/bots/faq#what-messages-will-my-bot-get) | Сверены ошибки клиентской отправки, тип доступа к MTProto history и ограничения наблюдения бота. |
| [Telegram FAQ](https://telegram.org/faq), [Channels tour](https://telegram.org/tour/channels) | Проверены нативная Communities и публичное чтение канала. |

Прямое получение официальных HTML-страниц из shell получило HTTP 403. Чтение успешно выполнено через web connector по тем же каноническим URL. Дата среза относится к чтению документации. Живых вызовов Bot API/MTProto, клиентских испытаний и работы с реальными ботами или пользователями не было.
