"""R4 project gallery. Run from apps/mini-app after build. Only intercepted local fixtures."""
import os
from pathlib import Path
from shutil import which
from time import time
from urllib.parse import urlparse

from playwright.sync_api import expect, sync_playwright

OUT = Path(os.environ["R4_OUT"])
WIDTH = int(os.environ.get("R4_WIDTH", "390"))
DIST = Path(__file__).resolve().parents[1] / "dist"
BASE = "https://local.invalid/app/"
P, C, ACTOR = "ft-project-club", "ft-community-club", "subj-tg-111"
project = dict(project_id=P, community_id=C, name="Книжный клуб", version=2,
               state="ACTIVE", presentation_role="OWNER", default_locale="ru")
entry = dict(project, connection_assurance="DEVICE_ED25519_V1", authority_version=9,
             step="resource", resource_id=None, binding_id=None, links_stale=False,
             resource_count=1, pending_connection_count=0, primary_connection_pending=False, recent_events=[dict(kind="connected", at=1700000000)],
             problem_resources=[], description="Читаем и обсуждаем книги вместе")
draft = dict(project_id="ft-project-draft", community_id="draft", name="Лекторий",
             version=1, state="STAGED", step="project", resource_id=None, binding_id=None, links_stale=False)
ws = dict(version=7, selected_project_id=P, projects=[entry, draft, dict(draft, project_id="ft-project-photo",
                      community_id="photo", state="ACTIVE", name="Фотостудия")])
group = dict(resource_id="group-1", name="Обсуждения", community_id=C, resource_type="GROUP",
             kind="TELEGRAM_SUPERGROUP", state="ACTIVE", role="PRIMARY", version=1,
             provider_chat_id="-100123456", evidence_id="checked", is_administrator=True,
             can_invite_users=True, observed_at="2025-06-01T12:00:00Z", reason_code="LIVE_TELEGRAM_ADMIN_OBSERVED")
binding = dict(primary_resource_id="group-1", project_id=P, bot_id="12345", binding_id="binding",
               binding_state="ACTIVE", checked_at="2025-06-01T12:00:00Z", external_state="UNKNOWN",
               guard_capable=False, guard_assigned=False, custody_receipt_id="receipt", rights=["invite"], version=1, credential_epoch=1, binding_epoch=1)
rights = ["team.read", "capability.delegate", "project.read", "ticket.read", "ticket.review", "ticket.reply"]
members = [
    dict(subject_id=ACTOR, role_label="OWNER", capabilities=rights, state="ACTIVE",
         grants=[dict(grant_id="ft-root-protected", version=1, resource_id=None, delegable=True)]),
    dict(subject_id="subj-tg-555", role_label="MEMBER", state="ACTIVE", capabilities=["project.read"],
         grants=[dict(grant_id="leaf", version=7, resource_id=None, delegable=False)])]
invites = []
phase = "active"
expires = int(time()+3600)*1000


def serve(route):
    request = route.request
    url = urlparse(request.url)
    path = url.path
    if url.netloc != "local.invalid":
        return route.abort()
    if path.startswith("/app/assets/"):
        return route.fulfill(path=DIST / path[5:])
    if path.startswith("/app/vendor"):
        return route.fulfill(body="", content_type="application/javascript")
    if path.startswith("/app/"):
        return route.fulfill(path=DIST / "index.html")
    if path == "/v2/runtime":
        return route.fulfill(json=dict(environment="pilot", ft_operator_profile=True,
                                       capabilities=dict(synthetic_personas=False)))
    q = request.post_data_json or {}
    op = q.get("op")
    actor = {"review": "subj-tg-333", "bot-review": "subj-tg-333", "recipient": "subj-tg-555"}.get(phase, ACTOR)

    def ok(**result):
        return route.fulfill(json=dict(request_id=q.get("request_id", "fixture"), result=result,
                                       correlation_id="fixture"))

    if "session.read" in path:
        return ok(subject_id=actor, session_id="fixture", role="member", purpose="STANDARD",
                  version=1, capability_version=1)
    if "preferences.read" in path:
        return ok(locale="ru", reduced_motion=True, version=1)
    if "FT.platform.admin" in path:
        return ok(subject_id=actor, global_owner=False, rights=[], spaces=[dict(kind="personal")])
    if "home.context" in path:
        return ok(subject_id=actor, projects=[dict(project, presentation_role="OWNER" if actor == ACTOR else "MEMBER")], active_project_id=P, active_community_id=C)
    if "home.read" in path:
        return ok(community_id=C, name=project["name"], description="", publication_state="PUBLISHED",
                  actions=[], grant=dict(state="ACTIVE"), observation="UNKNOWN", permitted_actions=[])
    if "FT.projects" in path:
        if op == "list":
            return ok(**ws) if actor == ACTOR else ok(version=1, projects=[], selected_project_id=None)
        if op == "my_applications":
            return ok(communities=[])
        if op in ("access_offer", "support_offer"):
            return ok(available=False)
        if op == "switch":
            ws.update(selected_project_id=q["project_id"], version=ws["version"] + 1)
            return ok(**ws)
        if op == "activate":
            return ok(**ws, project_id=P, activation_operation_id="fixture")
        if op == "owner_enter":
            return ok(project_id=P)
        if op == "owner_options":
            grant = dict(tenant=P, owner=ACTOR, recipient="subj-tg-555", ownerName="Владелец",
                         recipientName="Участник клуба", permitted=True, expiresAtMs=int(time()+3600)*1000,
                         actor=ACTOR, command="CR-12.owner.transfer.v1", selector="subj-tg-555", version=1)
            pending, reviews = [], []
            if phase == "review":
                pending.append(dict(grant, reviewer=actor, state="PENDING", projectName=project["name"],
                                    approvalId="approval", intentId="intent", expiresAtMs=expires))
            if phase == "bot-review":
                reviews.append(dict(tenant=P, command="CR-01.binding.transfer.v1", bindingId="binding", version=1,
                                    approvalId="review", intentId="intent-bot", expiresAtMs=expires, botId="12345",
                                    sourceTenant=P, destinationTenant="ft-project-photo", state="PENDING"))
            if phase == "recipient":
                grant.update(actor=actor, command="CR-12.owner.transfer.accept.v1", transferId="transfer")
                del grant["selector"]
            return ok(project_id=P, actor=actor, grants=[] if pending or reviews else [grant], pending=pending,
                      review_available=True, binding_reviews=reviews)
        if op == "owner_factors":
            return ok(project_id=P, factors=[dict(factor_id="local", version=1)])
    if "FT.commands" in path and op == "factor_list":
        return ok(project_id=P, factors=[dict(factor_id="local", version=1)])
    if "assurance.establish" in path:
        assert q["input"]["op"] == "confirm"
        return ok(intent_id="test", challenge_id="fixture", next_action="PROVE", expires_at=int(time())+300)
    if "project.read" in path:
        return ok(**project, resource_setup=None)
    if "resource.read" in path:
        return ok(items=[] if phase == "empty" else [dict(group, state="STAGED", evidence_id=None,
                  is_administrator=False, can_invite_users=False) if phase in ("token", "stage", "verify") else group], next_cursor=None)
    if "binding.list" in path:
        return ok(items=[dict(binding, binding_state="STAGED")] if phase in ("verify", "activate")
                  else [binding] if phase == "active" else [], next_cursor=None)
    if "custody.status" in path:
        return ok(receipts=[dict(resource_id="group-1", purpose="STAGE", receipt_state="STORED",
                   receipt_usable=True, bot_identity="TELEGRAM_GET_ME", bot_id="12345", custody_receipt_id="receipt",
                   receipt_version=1, expires_at=int(time())+300)] if phase == "stage" else [])
    if "team.list" in path:
        return ok(project_id=P, members=members, invitations=invites, team_activity=[dict(action="INVITED", at="2025-04-02T12:00:00Z",
                  recipient_subject_id="subj-tg-222", role_label="MODERATOR")] if invites else [],
                  available_capabilities=rights, next_cursor=None)
    if "FT.connection" in path:
        assert q["request"]["scope"]["tenant_id"] == P
        if op == "confirm":
            return ok(challenge_id="fixture", expires_at=4070908800, enrolling=not invites)
        if op == "prove":
            return ok(proof_id="fixture-proof", expires_at=4070908800)
    if "capability.invite" in path:
        assert q["input"] == dict(recipient_selector="subj-tg-222", role_label="MODERATOR",
                                  capabilities=["team.read"], resource_id="group-1")
        invite = dict(id="pending", version=1, recipient_subject_id="subj-tg-222", role_label="MODERATOR",
                      state="PENDING", capabilities=["team.read"], expires_at="2099-04-02T12:00:00Z")
        invites.append(dict(invite, inviter_subject_id=ACTOR, resource_id="group-1"))
        return ok(**invite)
    return route.fulfill(status=403, json={})


def capture(page, number):
    page.evaluate("document.fonts.ready")
    if number not in (133, 135, 139, 140, 141, 143, 144, 147, 148):
        page.evaluate("window.scrollTo({top:0,behavior:'instant'})")
    assert page.evaluate("document.documentElement.scrollWidth <= innerWidth"), number
    assert not page.locator('input[type=password]').evaluate_all("els => els.some(el => el.value)")
    for suffix, full in [("", False), ("-full", True)]:
        page.screenshot(path=OUT / f"{number:03}{suffix}.png", full_page=full, animations="disabled")
    print("captured", number, flush=True)


def gallery(page):
    global phase
    def click(name):
        page.get_by_role("button", name=name, exact=True).click()

    def go(route):
        page.goto(BASE + route)
        page.wait_for_load_state("networkidle")

    def snap(number):
        capture(page, number)

    if os.getenv("R41_S3") == "1":
        phase = "token"
        go("workspace")
        page.get_by_text("Боты и группы", exact=True).first.click()
        page.get_by_text("Другие настройки", exact=True).click()
        page.get_by_test_id("setup-tab-custody").click()
        mode = page.get_by_test_id("custody-mode")
        expect(mode).to_contain_text("Telegram")
        expect(page.locator("input[type=password]")).to_have_count(0)
        snap(125)
        mode.get_by_role("button", name="Перейти к подключению").click()
        field = page.locator('input[name="token"]')
        expect(field).to_be_visible()
        expect(page.get_by_text("Реальное подключение", exact=False)).to_be_visible()
        expect(page.locator('a[href*="BotFather"]')).to_be_hidden()
        snap(119)
        page.locator("details").filter(has_text="BotFather").locator("summary").click()
        expect(page.locator('a[href*="BotFather"]')).to_be_visible()
        capture(page, 1191)
    if os.getenv("R41_S3"):
        phase = "active"
        for tab, num in [("binding", 126), ("lifecycle", 127)]:
            go("workspace")
            page.get_by_text("Боты и группы", exact=True).first.click()
            page.get_by_text("Другие настройки", exact=True).click()
            page.get_by_test_id("setup-tab-" + tab).click()
            expect(page.get_by_test_id(tab + "-panel")).to_be_visible()
            page.wait_for_load_state("networkidle")
            snap(num)
        return

    go("create")
    page.locator("input[name=name]").fill("Лекторий")
    page.locator("textarea").fill("Встречи и лекции нашего клуба")
    snap(107)
    go("projects")
    page.locator(".ft-project-name").filter(has_text="Лекторий").click()
    expect(page.get_by_role("button", name="Активировать проект")).to_be_visible()
    snap(108)
    click("← Все проекты")
    page.locator(".ft-project-name").filter(has_text="Книжный клуб").click()
    expect(page.get_by_text("Задачи проекта", exact=True)).to_be_visible()
    expect(page.get_by_test_id("connection-step")).to_have_count(0)
    click("Проверить бота и команды")
    expect(page.get_by_test_id("connected-bot")).to_be_visible()
    page.locator("summary").filter(has_text="Статистика").click()
    snap(110)
    click("Редактировать проект")
    expect(page.locator("textarea")).to_be_visible()
    snap(112)
    click("Отмена")
    go("setup")
    snap(113)
    page.get_by_test_id("setup-ownership").click()
    click("Открыть раздел передачи")
    offer = page.get_by_role("button", name="Предложить передачу владения")
    expect(offer).to_be_disabled()
    snap(145)
    page.get_by_role("checkbox").check()
    expect(offer).to_be_enabled()
    offer.click()
    click("Начать подтверждение")
    expect(page.get_by_role("dialog").locator("select")).to_be_visible()
    snap(146)
    click("Отменить")
    page.locator('[data-r4-level="ownership"] [data-r4-back]').click()
    expect(page.get_by_test_id("setup-open-connection")).to_be_visible()
    go("workspace")
    snap(111)
    page.get_by_text("Боты и группы", exact=True).first.click()
    links = page.locator(".r3-links")
    expect(links.locator("summary")).to_have_count(2)
    snap(114)
    click("Список")
    snap(115)
    links.locator("summary").first.click()
    click("Открыть бота")
    expect(page.get_by_text("Подключение и команды")).to_be_visible()
    snap(116)
    page.locator('[data-r4-level="bot"]').get_by_text("Обсуждения", exact=True).click()
    expect(page.get_by_test_id("resources-list")).to_contain_text("Обсуждения")
    click("← К боту")
    expect(page.locator('[data-r4-level="bot"]')).to_be_visible()
    click("← Боты и группы")
    expect(links.locator(".rl-list")).to_have_count(2)
    links.locator("summary").last.click()
    click("Открыть ресурс")
    expect(page.get_by_test_id("resources-list")).to_contain_text("Обсуждения")
    snap(117)
    click("← Боты и группы")
    for tab, number in [("resources", 124), ("custody", 125), ("binding", 126), ("lifecycle", 127)]:
        page.get_by_text("Другие настройки", exact=True).click()
        page.get_by_test_id("setup-tab-" + tab).click()
        expect(page.get_by_test_id(tab + "-panel")).to_be_visible()
        if tab == "resources":
            expect(page.get_by_test_id("resources-list")).to_contain_text("Обсуждения")
        snap(number)
        if tab == "resources":
            click("Добавить ресурс")
            page.get_by_label("Название ресурса").fill("Новости клуба")
            snap(128)
            click("← Ресурсы проекта")
    for phase, number, selector in [("empty", 118, '[data-testid="connection-step"]'),
                                    ("token", 119, 'input[name="token"]'), ("stage", 120, '[data-testid="connection-step"]'),
                                    ("verify", 121, '[data-testid="bot-permissions"]'),
                                    ("activate", 122, '[data-testid="connection-step"]'),
                                    ("active", 123, '[data-testid="connected-bot"]')]:
        go("setup")
        page.get_by_test_id("setup-open-connection").click()
        expect(page.locator(selector)).to_be_visible()
        if number == 118:
            snap(109)
            page.get_by_label("Название группы или супергруппы").fill("Обсуждения")
        if number == 123:
            page.get_by_test_id("connected-bot").locator("summary").click()
        if number < 123:
            expect(page.get_by_test_id("connection-step")).to_contain_text(f"Шаг {number-117} из 5")
        snap(number)
    go("team")
    expect(page.get_by_text("Участники · 2", exact=True)).to_be_visible()
    snap(134)
    page.locator("summary").filter(has_text="Вы").first.click()
    snap(135)
    click("Пригласить")
    page.get_by_label("Номер пользователя Telegram").fill("222")
    page.get_by_role("combobox", name="Роль").select_option("MODERATOR")
    snap(136)
    click("Продолжить")
    page.get_by_label("Область доступа").select_option("group-1")
    page.get_by_label("Смотреть команду").check()
    snap(137)
    click("Продолжить")
    expect(page.get_by_text("Проверьте приглашение")).to_be_visible()
    snap(138)
    click("← Назад")
    expect(page.get_by_label("Смотреть команду")).to_be_checked()
    click("Продолжить")
    click("Проверить возможность приглашения")
    click("Привязать устройство и создать код")
    expect(page.get_by_text("Приглашение создано.", exact=False)).to_be_visible()
    click("Отменить приглашение")
    expect(page.get_by_text("Подтвердить отмену")).to_be_visible()
    snap(139)
    click("Состав")
    page.get_by_text("Telegram № 555", exact=True).click()
    snap(140)
    click("Отозвать доступ")
    expect(page.get_by_text("Будут отозваны", exact=False)).to_be_visible()
    click("Проверить устройство")
    expect(page.get_by_text("Подтвердить отзыв", exact=True)).to_be_visible()
    snap(141)
    page.get_by_text("Назад", exact=True).click()
    invites.append(dict(id="mine", version=1, recipient_subject_id=ACTOR, role_label="MEMBER",
                        inviter_subject_id="subj-tg-333", state="PENDING", capabilities=["team.read"],
                        expires_at="2099-04-02T12:00:00Z"))
    click("Обновить")
    page.get_by_role("button", name="Приглашения").click()
    expect(page.get_by_text("Принять приглашение", exact=True)).to_be_visible()
    snap(142)
    click("История")
    page.locator("summary").filter(has_text="История действий").click()
    expect(page.get_by_text("Приглашение создано", exact=True)).to_be_visible()
    snap(143)
    go("")
    page.get_by_text("Вступить в команду проекта по коду", exact=True).click()
    expect(page.get_by_test_id("join-project-code")).to_be_visible()
    snap(144)
    go("setup")
    page.get_by_test_id("setup-open-connection").click()
    click("Токен и отключение")
    click("Заменить токен")
    expect(page.locator('input[type=password]')).to_be_visible()
    snap(129)
    page.locator('[data-r4-level="lifecycle"] [data-r4-back]').click()
    click("Отключить бота от группы")
    expect(page.get_by_text("Подписать отключение привязки")).to_be_visible()
    snap(130)
    click("Отмена")
    click("← К боту")
    click("Перенос бота")
    click("Перенести привязку")
    page.get_by_label("Целевой проект").select_option("ft-project-photo")
    snap(131)
    click("Подтвердить выбор")
    page.locator('select[name="factor"]').select_option("local")
    snap(132)
    click("Отменить")
    for phase in ("bot-review", "review", "recipient"):
        go("workspace")
        page.get_by_text("Мои согласования и входящие передачи", exact=True).click()
        if phase == "review":
            page.get_by_text("Открыть раздел передачи", exact=True).scroll_into_view_if_needed()
            capture(page, 34)
        click("Открыть раздел передачи")
        if phase == "bot-review":
            click("Проверить заявку перед одобрением")
            expect(page.get_by_text("Одобрить перенос", exact=True)).to_be_visible()
            snap(133)
        elif phase == "review":
            page.get_by_text("Одобрить передачу", exact=True).scroll_into_view_if_needed()
            expect(page.get_by_text("Одобрить передачу", exact=True)).to_be_visible()
            snap(147)
        else:
            expect(page.get_by_role("button", name="Принять владение")).to_be_disabled()
            snap(148)


if __name__ == "__main__":
    OUT.mkdir(parents=True, exist_ok=True)
    with sync_playwright() as pw:
        browser = pw.chromium.launch(executable_path=os.getenv("FT_BROWSER") or which("chromium"))
        page = browser.new_page(locale="ru-RU", viewport=dict(width=WIDTH, height=844), service_workers="block")
        page.set_default_timeout(8000)
        errors = []
        page.on("pageerror", lambda e: errors.append(str(e)))
        page.context.add_cookies([dict(name="genezis_csrf", value="fixture", url=BASE)])
        page.route("**/*", serve)
        try:
            gallery(page)
            assert not errors, errors
        finally:
            browser.close()
