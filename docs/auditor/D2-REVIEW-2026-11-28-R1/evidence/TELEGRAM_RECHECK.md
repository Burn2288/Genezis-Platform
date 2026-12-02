# Official Telegram contract recheck

Date:2026-11-28UTC. Documents only; no API method invoked.

Reviewed official https://core.telegram.org/bots/api and https://core.telegram.org/bots/webapps.

- Bot API baseline10.5 dated2026-11-22; BotFullInfo/getMe and setMySettings exist.
- ChatJoinRequest.query_id is optional and belongs to assigned guard processing. When present, the initial sendChatJoinRequestWebApp or direct answerChatJoinRequestQuery must be called within10seconds.
- answerChatJoinRequestQuery result is approve/decline/queue; showing the app and deciding the request are separate actions.
- BotFullInfo.supports_join_request_queries expresses support; ChatFullInfo.guard_bot reports assignment only to chat administrators. Configuration support alone is not guard assignment.
- Mini Apps must validate initData on the backend; initDataUnsafe is not authority.

Primary anchors: /bots/api#chatjoinrequest, #sendchatjoinrequestwebapp, #answerchatjoinrequestquery, #botfullinfo, #chatfullinfo, #setmysettings; /bots/webapps#launching-mini-apps-on-chat-join-requests and #validating-data-received-via-the-mini-app.

Conclusion: the checked D2 adapter boundaries are materially consistent with these official contracts. State-vocabulary issue A03 is internal documentation consistency. Client setup/behavior, actual delivery, completion lifetime and live reconciliation are future NOT_RUN tests. This is not blanket verification of every API table row.
