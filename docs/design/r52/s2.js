function adminHome(v,series=true){
  const variant=["A","B","C"].includes(v)?v:"A";
  const menu=[
    ["users","Пользователи"],
    ["project","Проекты"],
    ["bot","Боты и группы"],
    ["shield","Администраторы"],
    ["headset","Поддержка"],
    ["history","Журнал действий"],
    ["settings","Настройки платформы"]
  ];
  const metrics=[
    ["1 284","Активные","Активные пользователи"],
    ["126","Новые","Новые пользователи"],
    ["3 840","Участники","Участники сообществ"],
    ["24","Обращения","Открытые обращения"]
  ];
  const events=[
    ["user","Новый пользователь","Анна Смирнова","14:32"],
    ["project","Создан проект","Книжный клуб","14:18"],
    ["bot","Подключён бот","Лекторий","13:56"],
    ["headset","Новое обращение","Вопрос о доступе","13:41"],
    ["shield","Изменены права","Алексей Орлов","13:15"]
  ];
  const search=`
    <div class="adm52-search row">
      <label class="row">
        ${icon("search")}
        <input type="search" placeholder="Поиск по разделам"
          aria-label="Поиск по разделам"
          oninput="const r=this.closest('.adm52'),q=this.value.trim().toLowerCase();let n=0;r.querySelectorAll('[data-section]').forEach(b=>{b.hidden=!b.dataset.section.toLowerCase().includes(q);if(!b.hidden)n++});r.querySelector('.adm52-empty').hidden=!!n">
      </label>
      <button aria-label="Справка" aria-expanded="false"
        onclick="const p=this.closest('.adm52').querySelector('.adm52-help');p.hidden=!p.hidden;this.setAttribute('aria-expanded',String(!p.hidden))">
        ${icon("help")}
      </button>
    </div>
    <div class="adm52-help panel" hidden>
      Найдите раздел по названию. Активные и новые пользователи
      учитываются за 7 дней. Участники сообществ и открытые
      обращения показаны на текущий момент.
    </div>`;
  const metric=i=>`
    <div class="adm52-metric" title="${metrics[i][2]}">
      <strong>${metrics[i][0]}</strong>
      <small>${metrics[i][1]}</small>
    </div>`;
  const trend=series?`
    <div class="adm52-trend">
      <div class="between">
        <small>Активные пользователи по дням</small>
        <span>+12% за неделю</span>
      </div>
      <div class="adm52-chart">${series?chart("admin"):""}</div>
    </div>`:"";
  const more=`<button class="adm52-more row" data-action="statistics">
    Подробнее ${icon("arrow")}</button>`;
  const stats=variant==="C"?`
    <section class="adm52-stats panel">
      <div class="adm52-task row">
        <span class="adm52-task-icon">${icon("headset")}</span>
        <div><strong>24</strong><span>Открытых обращений</span></div>
        <button class="row" data-action="support">К очереди ${icon("arrow")}</button>
      </div>
      <div class="between adm52-caption">
        <h2>Аналитика · 7 дней</h2>${more}
      </div>
      <div class="adm52-metrics">${[0,1,2].map(metric).join("")}</div>
      ${trend}
    </section>`:variant==="B"?`
    <section class="adm52-stats panel">
      <div class="between adm52-caption">
        <h2 class="row">${icon("chart")} Обзор платформы</h2>
        ${more}
      </div>
      <div class="adm52-hero">
        <div class="adm52-main">
          <small>Активные за 7 дней</small>
          <strong>1 284</strong>
        </div>
        ${series?`<div class="adm52-mini">
          <span>+12% за неделю</span>
          <div class="adm52-chart" aria-label="Активные пользователи по дням за неделю">${chart("admin")}</div>
        </div>`:""}
      </div>
      <div class="adm52-metrics">${[1,2,3].map(metric).join("")}</div>
    </section>`:`
    <section class="adm52-stats panel">
      <div class="between adm52-caption">
        <h2>Активность · 7 дней</h2>${more}
      </div>
      <div class="adm52-metrics">${[0,1,2,3].map(metric).join("")}</div>
      ${trend}
    </section>`;
  const sections=`
    <nav class="adm52-menu panel" aria-label="Управление платформой">
      ${menu.map(([key,title])=>`
        <button class="adm52-link row" data-section="${title}" data-action="${key}">
          <span class="adm52-icon">${icon(key)}</span>
          <span>${title}</span>
          ${variant==="C"&&key==="headset"?'<b>24</b>':""}
          ${icon("arrow")}
        </button>`).join("")}
      <div class="adm52-empty" hidden>Разделы не найдены</div>
    </nav>`;
  const event=([key,title,object,time])=>`
    <div class="adm52-event row">
      ${icon(key)}
      <div><span>${title}</span><small>${object}</small></div>
      <small>${time}</small>
    </div>`;
  const count=variant==="A"?3:2;
  return `<div class="adm52 adm52-${variant}">
    ${variant==="A"?search+stats:stats+search}
    ${sections}
    <section class="adm52-events">
      <h2>Последние события</h2>
      <div class="panel">
        ${events.slice(0,count).map(event).join("")}
        <details>
          <summary>
            <span>Ещё ${events.length-count} события</span>
            <span>Свернуть</span>${icon("arrow")}
          </summary>
          ${events.slice(count).map(event).join("")}
        </details>
      </div>
    </section>
  </div>`;
}
