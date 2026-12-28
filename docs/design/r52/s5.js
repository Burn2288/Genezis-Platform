function userHome(v,mode="new"){
  const empty=mode==="empty", quiet=mode==="quiet";
  const premium=v==="B", smart=v==="C";
  const metrics={
    new:["Новые участники","47","+12% к прошлой неделе"],
    flow:["Движение участников","+47 / −15","Вступили / вышли"],
    net:["Чистый прирост","+32","47 вступили · 15 вышли"],
    negative:["Чистый прирост","−8","19 вступили · 27 вышли"],
    active:["Активные участники","386","Уникальных за неделю"]
  };
  const [label,value,delta]=metrics[mode]||metrics.new;
  const btn=(i,s,k)=>`<button class="row u-action" data-action="${k}">
    <i>${icon(i)}</i><span>${s}</span></button>`;
  const link=(i,s,k,meta="")=>`<button class="row u-link" data-action="${k}">
    <i>${icon(i)}</i><span>${s}${meta?`<small>${meta}</small>`:""}</span>${icon("arrow")}</button>`;
  const greeting=`<div class="between u-greet">
    <h1>${empty||quiet?"Добрый день!":"Добрый день, Никита!"}</h1>
    <button aria-label="Справка" data-action="help">${icon("help")}</button>
  </div>`;
  const invite=`<details class="u-invite">
    <summary class="row">${icon("invite")}Есть приглашение?${icon("arrow")}</summary>
    <div class="panel">
      ${link("users","Вступить в сообщество","joinCommunity")}
      ${link("team","Войти в команду проекта","joinTeam")}
    </div>
  </details>`;
  const start=`<section class="panel u-start">
    <svg viewBox="0 0 184 112" width="184" height="112" fill="none" aria-hidden="true">
      <ellipse cx="92" cy="56" rx="80" ry="35" stroke="currentColor" opacity=".19" transform="rotate(-18 92 56)"/>
      <ellipse cx="92" cy="56" rx="80" ry="35" stroke="currentColor" opacity=".15" transform="rotate(18 92 56)"/>
      <path d="M92 12 132 34V78L92 100 52 78V34Z" fill="currentColor" fill-opacity=".09" stroke="currentColor" stroke-opacity=".4"/>
      <path d="m52 34 40 23 40-23M92 57v43" stroke="currentColor" stroke-opacity=".45"/>
      <path d="M92 30v24M80 42h24" stroke="currentColor" stroke-width="3" stroke-linecap="round"/>
      <circle cx="29" cy="78" r="4" fill="currentColor"/>
      <circle cx="154" cy="34" r="3" fill="currentColor"/>
    </svg>
    <h2>Начните с первого проекта</h2>
    <p>Объедините группу и бота, настройте правила и пригласите участников.</p>
    <button class="row u-create" data-action="create">${icon("plus")}Создать проект</button>
  </section>`;
  const head=`<div class="between u-head">
    <div><h2>Книжный клуб «Маяк»</h2>
      <small>${quiet?"Ваше сообщество":"1 284 участника · 7 дней"}</small>
    </div>
    <button data-action="widget" aria-label="Настроить сводку">${icon("sliders")}</button>
  </div>`;
  const pending=`<button class="row u-pending" data-action="queue">
    <i>${icon("users")}</i><span><b>6 заявок</b> на рассмотрении</span>${icon("arrow")}
  </button>`;
  const metric=`<div class="u-metric">
    <small>${label}</small>
    <div class="row"><strong>${value}</strong>
    <span class="${mode==="negative"?"u-down":mode==="new"?"u-up":""}">${delta}</span></div>
  </div>`;
  const widget=`<section class="panel u-widget">
    ${head}
    ${quiet?`<div class="u-quiet row">${icon("shield")}<span>Сообщество подключено
      <small>Статистика пока недоступна</small></span></div>`:
      `${metric}<div class="u-chart">${chart(mode)}</div>${smart?"":pending}`}
  </section>`;
  const actions=`<section class="u-actions">
    ${v==="A"?"":"<h2>Быстрые действия</h2>"}
    <div class="u-grid">
      ${btn("bolt","Команды и правила","rules")}
      ${quiet?"":btn("chart","Аналитика","analytics")}
      ${btn("headset","Обращения","support")}
      ${quiet?"":btn("access","Контроль доступа","entryControl")}
    </div>
  </section>`;
  const events=`<section class="u-events">
    <h2>Последние события</h2>
    <div class="panel">
      ${quiet?
        link("team","Вы вошли в команду","workspace","Сегодня, 10:24"):
        link("mail","Новое обращение","support","Сегодня, 12:48")+
        link("check","Одобрена заявка на вступление","queue","Сегодня, 11:32")}
      ${link("bot","Бот подключён","setup","Вчера, 18:05")}
    </div>
  </section>`;
  const tasks=`<section class="panel u-tasks">
    <div class="between"><h2>Требуют внимания</h2>${icon("clock")}</div>
    ${pending}
    ${link("headset","2 новых обращения","support")}
  </section>`;
  return `<div class="polish usr52 u-${v}">
    ${greeting}
    ${empty?start:smart&&!quiet?
      tasks+widget+actions+events:
      widget+actions+events}
    ${invite}
  </div>`;
}
