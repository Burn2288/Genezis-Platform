"""R4 ADMIN actions against isolated synthetic responses. Run from apps/mini-app with dist/ available."""
import os
from pathlib import Path
from shutil import which

width = int(os.environ.get("R4_WIDTH", "390"))
output = os.environ.get("R4_OUT")
if output:
    Path(output).mkdir(parents=True, exist_ok=True)

from playwright.sync_api import expect, sync_playwright
from urllib.parse import urlparse
with sync_playwright() as p:
    b = p.chromium.launch(executable_path=which('chromium'))
    page = b.new_page(locale='ru-RU')
    page.set_default_timeout(5000)
    errors = []
    page.on('pageerror', lambda e: errors.append(str(e)))

    settings = dict(version=1, presentation=dict(name='GENEZIS', description='', greeting='Привет',
                                                launch_label='Открыть GENEZIS', default_locale='ru'))
    ticket = dict(ticket_id="t1", tenant_id="p1", project="Клуб", title="Проверка",
               kind="COMPLAINT", state="OPEN", assignment="UNASSIGNED",
               created=1700000000, updated=1700000100)

    extra = dict(version=1, assignees=["a", "b"], can_reply=True, messages=[], notes=[],
                 can_note=True, can_close=True, can_reopen=False, resolution=None)
    extra["messages"] = [dict(body="Первое уточнение", customer=True, created=1700000010),
                         dict(body="Первый ответ", customer=False, created=1700000020)]
    events, audit_filters = [], []
    candidate = "subj-tg-777"
    extra["diagnostics"] = [dict(operation_id="operation-1", visibility="OP_REDACTED",
                                 created=1700000030, summary="PRIVATE-CONTENT"),
                            dict(operation_id="private-op", visibility="INTERNAL", created=1700000031)]
    keys = set()
    extra.update(escalation_target="ESCALATED",hours=dict(policy_version=1,days=31,start="09:00",end="18:00",
        time_zone="UTC+03:00",checked_at=1700000000,window_state="CLOSED",next_window_start=1700050000))
    origin = 'https://local.invalid'
    row = ticket
    ceiling = dict(max_projects=10,max_rules=20,max_resources=10,max_exports_per_day=20)
    settings.update(ceiling=ceiling,defaults=dict(**ceiling,rules_enabled=True,spaces_enabled=True,
        exports_enabled=True,notify_tickets=True,notify_failures=True,timezone_minutes=0,support_email="",support_handle=""),
        access=dict(registration_open=True,closed_testing=False,maintenance=False,allowed_ids=[],maintenance_message=""))
    plan_rights=["portal.plan.read","portal.plan.manage"]
    project=dict(project_id="proj-alpha",community_id="comm-alpha",name="Club",state="ACTIVE",
                 presentation_role="OWNER",version=1,default_locale="ru")
    plan=dict(tenant_id="proj-alpha",plan_id="pol-alpha-plan",plan_tier="FREE",version=4,
              billing_payments_enabled=False,entitlement_grants_admin_rights=False,rules_used=3,resources_used=10,
              exports_used=21,last_change_reason=None,limits=dict(max_rules=2,max_resources=2,
              max_exports_per_day=1,retention_days=7,custom_spaces_enabled=False))
    operations={action:dict(event_id=action,project_id="proj-alpha",resource_id="r1",command_id="example",
        state=state,created_at=1700000000,control=dict(version=2,action=action))
        for action,state in [("cancel","QUEUED"),("reconcile","UNKNOWN")]}
    bot=dict(bot_id="123",binding_id="binding",project_id="proj-alpha",resource_id="r1",status="ACTIVE",
             version=1,history=dict(created_at=1700000000,activated_at=1700010000,checked_at=1700020000,updated_at=1700030000))
    resource=dict(project_id="proj-alpha",resource_id="r1",name="TestGroup",resource_type="GROUP",
                  state="ACTIVE",created_at=1700000000,facts=dict(binding="ACTIVE",bot=bot,observed_at=1700010000,
                  rights=dict(admin=True,invite=True,restrict=False,delete=False,post=False)))
    access=dict(subject_id=candidate,version=0,restricted=False,reason=None)
    def serve(r):
        if urlparse(r.request.url).hostname != "local.invalid":
            return r.abort()
        req = r.request
        if req.url in [origin + "/v2/contracts/CR-11.ticket." + op + ".v1" for op in ("assign", "reply", "close", "reopen", "escalate")]:
            data = req.post_data_json
            assert req.headers["x-csrf-token"] == "fixture"
            assert data["scope"] == dict(kind="TENANT", tenant_id="p1")
            assert data["expected_version"] == extra["version"]
            assert data["idempotency_key"] and data["idempotency_key"] not in keys
            keys.add(data["idempotency_key"])
            result = {}
            if req.url.endswith("assign.v1"):
                staff = "a" if extra["version"] == 1 else "b"
                assert data["input"] == dict(ticket_id="t1", assignee_id=staff, reason_code="TRIAGE_ASSIGNED")
                row.update(state="ASSIGNED", assignment="ASSIGNED")
                extra.update(assignee_id=staff, assignees=["b" if staff == "a" else "a"])
            elif req.url.endswith("escalate.v1"):
                assert data["input"]==dict(ticket_id="t1",reason_code="TIER2_ESCALATION",target_queue_id="ESCALATED")
                row.update(state="OPEN",assignment="UNASSIGNED")
                extra.update(assignee_id=None,escalated_queue_id="ESCALATED")
            elif req.url.endswith("close.v1"):
                assert data["input"] == dict(ticket_id="t1", resolution_note="Готово")
                row.update(state="CLOSED")
                extra.update(can_note=False, can_reply=False, can_close=False, can_reopen=True,
                             resolution="Готово", assignees=[])
            elif req.url.endswith("reopen.v1"):
                assert data["input"] == dict(ticket_id="t1", body="Уточнение")
                row.update(state="OPEN", assignment="UNASSIGNED")
                extra.update(can_note=True, can_reply=True, can_close=True, can_reopen=False,
                             resolution=None, assignees=["a", "b"], assignee_id=None)
                extra["messages"].extend(dict(body=b, customer=False) for b in ("Готово", "Уточнение"))
            else:
                internal = extra["version"] in (4,8)
                body = "Для карточки" if extra["version"]==8 else "Для команды" if internal else "Здравствуйте"
                visibility = "INTERNAL" if internal else "PUBLIC"
                assert data["input"] == dict(ticket_id="t1", body=body, visibility=visibility)
                result["message_id"] = "m" + str(extra["version"])
                if internal:
                    extra["notes"].append(body)
                else:
                    extra["messages"].append(dict(body=body, customer=False))
            extra["version"] += 1
            result["ticket"] = dict(row, **extra, resolution_note=extra["resolution"])
            if result.get("message_id"):
                result["ticket"]["messages"] = [dict(message_id=result["message_id"], author_subject_id="owner",
                                                     visibility=visibility, body=body)]
            elif req.url.endswith("reopen.v1"):
                result["ticket"]["messages"] = [dict(author_subject_id="owner", visibility="PUBLIC",
                                                     body=m["body"]) for m in extra["messages"]]
            return r.fulfill(json=dict(request_id=data["request_id"], correlation_id="test", result=result))

        path = urlparse(r.request.url).path
        if path.startswith('/app/assets/'):
            return r.fulfill(path='dist/' + path[5:])
        if path.startswith('/app/vendor'):
            return r.fulfill(body='', content_type='application/javascript')
        if path.startswith('/app/'):
            return r.fulfill(path='dist/index.html')
        if path == '/v2/runtime':
            return r.fulfill(json=dict(environment='pilot', ft_operator_profile=True, capabilities=dict(synthetic_personas=False)))
        owner = role == 'owner'
        subject = 'owner' if owner else 'reader'
        if 'session.read' in path:
            return r.fulfill(json=dict(request_id='session', result=dict(
                subject_id=subject, session_id='session', role=role,
                purpose='STANDARD', version=1, capability_version=1)))
        if "home.context" in path:
            return r.fulfill(json=dict(request_id="home",result=dict(subject_id="owner",active_project_id="proj-alpha",
                active_community_id="comm-alpha",projects=[project])))
        if "home.read" in path:
            return r.fulfill(json=dict(request_id="read",result=dict(community_id="comm-alpha",name="Club",
                grant=dict(state="NONE"),actions=[],permitted_actions=[])))
        if "portal.projection" in path:
            assert req.post_data_json["scope"]==dict(kind="TENANT",tenant_id="proj-alpha")
            return r.fulfill(json=dict(request_id="portal",result=dict(tenant_id="proj-alpha",subject_id="owner",
                permitted_actions=plan_rights,entitlements=plan)))
        if "assurance." in path or "plan.change" in path:
            payload=req.post_data_json
            assert payload["scope"]==dict(kind="TENANT",tenant_id="proj-alpha")
            data=payload["input"]
            tier="PRO" if plan["plan_tier"]=="FREE" else "FREE"
            reason="TEST_PLAN_ASSIGN" if plan["version"]==4 else "TEST_PLAN_CHANGE"
            card_plan = plan["version"] == 6
            if card_plan: reason="TEST_CARD_CHANGE"
            if "browser.start" in path or "assurance.establish" in path:
                assert data["intent_command_id"]=="CR-19.plan.change.v1"
                assert data["intent_target_id"]==f'pol-alpha-plan-{reason}-{tier}-v{plan["version"]}' + ('-owner-'+candidate if card_plan else '')
                result=dict(authorization_url=origin+"/?handoff_id=test&state_nonce=test&browser_receipt_id=test",version=1) if "browser.start" in path else dict(reference_id="fixture-proof")
            elif "browser.complete" in path:
                result=dict(challenge_id="test",factor_receipt_id="test")
            else:
                assert data==dict(target_plan=tier,reason_code=reason)
                assert payload["expected_version"]==plan["version"]
                assert payload["security_references"]==dict(proof_id="fixture-proof")
                previous=plan["plan_tier"]
                plan.update(plan_tier=tier,version=plan["version"]+1,last_change_reason=reason,downgrade_preserved_data=True)
                plan["limits"]=dict(max_rules=20,max_resources=10,max_exports_per_day=20,retention_days=90,custom_spaces_enabled=True) if tier=="PRO" else dict(max_rules=2,max_resources=2,max_exports_per_day=1,retention_days=7,custom_spaces_enabled=False)
                result=dict(previous_tier=previous,plan_tier=tier,version=plan["version"],entitlements=plan)
            return r.fulfill(json=dict(request_id=payload["request_id"],result=result))
        if "plan.quota.check" in path:
            assert req.post_data_json["input"]["consume"] is False
            return r.fulfill(status=409,json=dict(code="QUOTA_EXCEEDED",retryable=False,
                field_errors=[dict(field="quota",reason="remaining=0,limit=2,used=3")]))
        if "diagnostics.read" in path:
            assert req.post_data_json["scope"]["tenant_id"]=="proj-alpha"
            return r.fulfill(json=dict(request_id="test",result=dict(status="DIAGNOSTICS_READY",
                scope=dict(kind="TENANT",tenant_id="proj-alpha"),diagnostic_entries=[])))
        if "CR-10.operation." in path:
            data=req.post_data_json
            action=path.split(".")[-2]
            assert data["scope"]==dict(kind="TENANT",tenant_id="proj-alpha",resource_id="r1")
            assert data["input"]==dict(operation_id=action) and data["expected_version"]==2
            op_row=operations[action]
            op_row.pop("control")
            op_row.update(state="CANCELLED" if action=="cancel" else "CONFIRMED")
            return r.fulfill(json=dict(request_id=data["request_id"],result=dict(operation_id=action,version=3,state=op_row["state"])))
        if path != '/v2/contracts/FT.platform.admin.v1':
            return r.fulfill(status=403, json={})
        assert r.request.headers['x-csrf-token'] == 'fixture'
        assert r.request.headers['x-contract-version'] == '1'
        body = r.request.post_data_json
        request_id = body.pop('request_id')
        op = body.pop('operation')
        calls.append(op)
        if op == 'context':
            rights = ["registry.read", "registry.manage", "audit.read"]
            result = dict(subject_id=subject, global_owner=owner, support_available=True, rights=rights,
                          spaces=[dict(kind='personal'), dict(kind='platform')])
        elif op == "permissions":
            result = dict(effective=["registry.manage","registry.read","audit.read"],
                          assignable=["registry.read","audit.read","audit.review"],owner_only=["registry.manage"])
        elif op in ("grant","change","suspend","resume","revoke"):
            version = len(events)
            assert op == ["grant","change","suspend","resume","revoke"][version]
            assert body["target_id"] == candidate and body["expected_version"] == version
            previous = admins.get(candidate)
            rights = ["registry.read"] if not version else ["registry.read","audit.read"]
            if version < 2:
                assert body["rights"] == rights
            else:
                assert "rights" not in body
            status = {"revoke":"revoked","suspend":"suspended"}.get(op,"active")
            result = dict(subject_id=candidate, status=status, rights=rights, version=version+1)
            admins[candidate] = result
            events.insert(0,dict(seq=version+1,actor="owner",target=candidate,operation=op,
                                  occurred_at="2025-01-03T12:00:00Z",previous=previous,result=result))
        elif op in ("user_restriction","restrict_user","unrestrict_user"):
            assert body["target_id"]==candidate
            if op!="user_restriction":
                assert body["expected_version"]==access["version"]
                restricted=op=="restrict_user"
                assert body.get("reason")==("Проверка" if restricted else None)
                access.update(version=access["version"]+1,restricted=restricted,reason=body.get("reason"))
            result=access
        elif op in ("projects","resources","timeline","resource_registry","bots","operations"):
            if op=="projects":
                item=dict(project_id="proj-alpha",name="Club",status="ACTIVE",owner_subject_id=candidate,created_at=1700000000)
                if "team_offset" in body:
                    assert body["owner_subject_id"]==candidate
                    item.update(team=dict(offset=0,next_offset=None,items=[dict(subject_id="member-test",role="ADMIN")]))
                items=[item] if body.get("q","") in "Club" else []
            elif op in ("resources","resource_registry"):
                items=[resource]
            elif op=="bots":
                items=[bot]
            else:
                items=[operations[body["operation_id"]]] if "operation_id" in body else list(operations.values())
            result=dict(items=items,total=len(items),offset=0,limit=body.get("limit",25),next_offset=None)
            if op=="resources": result["diagnostics_project"]="proj-alpha"
        elif op == 'list':
            result = dict(owner_id='owner', admins=list(admins.values()))
        elif op=="support":
            result=dict(subject_id=subject)
            if body["input"]["view"]=="QUEUE":
                result.update(items=[ticket],total=1,offset=0,limit=20)
            else:
                result.update(card=dict(ticket,body="Текст обращения",**extra))
        elif op in ("settings_read","settings_update"):
            if op=="settings_update":
                assert body["expected_version"]==settings["version"]
                assert body["input"]==settings["presentation"]
                settings.update(version=settings["version"]+1)
                for k in ("access","defaults"):
                    if k in body:
                        settings[k]=body[k]
            result=dict(subject_id="owner",can_edit=True,settings=settings)
        elif op == 'overview':
            assert body in ({},{"period_days":30},{"period_days":1})
            result = dict(period_days=body.get("period_days",7),active_users=4,new_users=2,groups=1,channels=2,known_members=5,open_tickets=1,bots=3,active_rules=7,problem_bindings=2,verified_users=len(ids), active_admins=1, suspended_admins=0,
                          revoked_admins=1, active_projects=4, staged_projects=3,
                          resources=8, operations=42)
        elif op == 'users':
            assert set(body) <= {'q','limit','offset','note_ticket','plans_offset','links_offset','tickets_offset'}
            offset, limit = body['offset'], body['limit']
            assert limit in (1,10)
            users = [dict(subject_id=i, last_activity_at=1768000000, global_owner=i == 'owner',
                          admin_status=admins.get(i, {}).get('status'),
                          version=admins.get(i, {}).get('version', 0))
                     for i in ids if body.get('q', '').lower() in i.lower()]
            for user in users:
                if user["subject_id"] != candidate:
                    continue
                user.update(registered_at=1700000000,owned_projects=1,identity_state="ESTABLISHED",
                    participation=dict(items=[dict(id="other",name="OtherProject",role="ADMIN")],more=False))
                if "plans_offset" in body:
                    user.update(plans=dict(offset=0,next_offset=None,items=[dict(project_id="proj-alpha",name="Club",
                        tier="FREE",default_plan=False,rules=[3,2],resources=[10,2],exports=[21,1])]))
                if "links_offset" in body:
                    user.update(links=dict(offset=0,next_offset=None,items=[dict(kind="BOT",id="123",project="Club",
                        project_id="proj-alpha",owner=True,binding_id="binding",resource_id="r1",version=1),
                        dict(kind="GROUP",id="r1",project="Club",project_id="proj-alpha",owner=True,name="TestGroup")]))
                if "tickets_offset" in body:
                    user.update(tickets=dict(offset=0,next_offset=None,items=[dict(id="t1",title="TicketOne",project="p1",state="OPEN")]))
                if "note_ticket" in body:
                    user.update(staff_notes=dict(ticket="t1",project="p1",can_note=True,notes=extra["notes"],version=extra["version"]))
            end = offset + limit
            result = dict(items=users[offset:end], offset=offset, limit=limit,
                          total=len(users), next_offset=end if end < len(users) else None)
        elif op == 'audit':
            assert role in ('owner', 'both', 'audit')
            audit_filters.append(body)
            result = [] if body.get("audit_actor")==candidate else events
        else:
            raise AssertionError(op)
        return r.fulfill(json=dict(request_id=request_id, result=result))

    page.route('**/*', serve)
    page.context.add_cookies([dict(name='genezis_csrf', value='fixture', url='https://local.invalid')])
    page.set_viewport_size(dict(width=width, height=844))
    ids = [candidate,'owner','reader','revoked','u'*120] + ['user-%02d' % i for i in range(10)]
    admins = {i:dict(subject_id=i, status=state, rights=['registry.read'], version=7)
              for i,state in [('reader','active'),('revoked','revoked')]}
    calls = []

    def button(label):
        return page.get_by_role('button', name=label, exact=True)

    def click(label):
        button(label).click()

    def shown(label):
        page.get_by_text(label, exact=False).first.wait_for()

    def fits():
        assert page.evaluate('document.documentElement.scrollWidth<=innerWidth')

    def card(subject):
        page.locator(f'button[data-subject="{subject}"]').click()
        shown("Статус учётной записи")
        fits()

    role = 'owner'
    page.goto('https://local.invalid/app/')
    page.get_by_text('Админ').first.click(); fits()
    def press(label):
        page.get_by_text(label,exact=True).first.click()
    def requested(op):
        return page.expect_response(lambda res: res.request.post_data_json.get("operation") == op)


    def shot(number, focus=None):
        page.wait_for_timeout(180)
        if focus is not None:
            focus.scroll_into_view_if_needed()
        else:
            page.evaluate("window.scrollTo(0,0)")
        fits()
        print("ADMIN",number,flush=True)
        if output and (not os.environ.get("R4_ONLY") or str(number) in os.environ["R4_ONLY"].split(",")):
            for suffix in ("","-full"):
                page.screenshot(path=str(Path(output)/f"{number:03d}{suffix}.png"),
                                full_page=bool(suffix),animations="disabled")

    def back():
        page.locator("[data-r4-back]:visible").last.click()

    shown("Активные пользователи")
    shot(9)
    third=page.locator(".s2-links .r3-row").nth(2).bounding_box()
    assert third and third["y"]+third["height"]<=844,third
    press("Все показатели")
    shot(10)
    press("Все показатели")
    press("Пользователи")
    shown("reader")
    shot(42)
    first=page.locator("button.at-link").first.bounding_box()
    assert first and first["y"]+first["height"]<=844,first
    page.get_by_role("button",name="Фильтры").click()
    page.get_by_label("Роль на странице").select_option(label="Владелец платформы")
    shown("owner")
    shot(43)
    page.get_by_role("searchbox").first.fill("777")
    click("Найти")
    shown("Показаны 1–1 из 1")
    shot(44)
    card(candidate)
    shot(45)
    click("Доступ пользователя")
    expect(button("Ограничить доступ")).to_be_disabled()
    page.get_by_label("Причина ограничения").fill("Проверка")
    shot(46)
    click("Ограничить доступ")
    shot(47)
    click("Подтвердить")
    shown("Доступ ограничен")
    shot(48)
    click("Снять ограничение")
    click("Подтвердить")
    shown("Ограничения нет")
    back()
    click("Участие в других проектах")
    shown("OtherProject")
    back()
    click("← К списку пользователей")
    expect(page.get_by_role("searchbox").first).to_have_value("777")
    back()
    # Staff permissions, versioned writes and history.
    press("Администраторы")
    shown("Даты сотрудника")
    shot(76)
    click("Назначить администратора")
    shown("reader")
    shot(77)
    card("owner")
    expect(button("Назначить администратором")).to_have_count(0)
    click("← К списку пользователей")
    card(candidate)
    shot(78)
    click("Назначить администратором")
    boxes = page.get_by_role("checkbox")
    expect(boxes).to_have_count(3)
    expect(boxes.last).to_be_disabled()
    boxes.first.check()
    shot(79)
    staff = page.locator("section.at-box").filter(has_text=candidate).last
    for index,action in enumerate(["Назначить", "Изменить права","Приостановить","Возобновить","Отозвать"]):
        if index >= 2:
            menu=staff.get_by_text("Управление доступом",exact=True)
            if not menu.evaluate("(el)=>el.parentElement.open"):
                menu.click()
        if index:
            staff.get_by_role("button",name=action,exact=True).click()
        if index==1:
            boxes.nth(1).check()
        click("К сводке")
        assert len(events)==index
        if index==0:
            shot(80)
        click("Сохранить")
        shown("Изменения сохранены.")
        assert len(events)==index+1 and calls[-1]=="list"
        if index==1:
            staff.get_by_text("Даты сотрудника").click()
            expect(staff).to_contain_text("2025")
            expect(staff).to_contain_text("2026")
    shot(81,staff)
    staff.get_by_text("Действия сотрудника").click()
    shown("Событий по запросу нет")
    shot(82)
    assert audit_filters[-1]==dict(audit_actor=candidate)
    click("← Назад")
    click("← Назад")
    assert not errors
    # Support queue, private notes and public reply lifecycle.
    press("Поддержка")
    page.get_by_label("Все категории").select_option("COMPLAINT")
    with requested("support") as query:
        click("Показать")
    assert query.value.request.post_data_json["input"]["kind"]=="COMPLAINT"
    shown("Проверка")
    shot(83)
    press("Проверка")
    shown("История переписки")
    shot(84)
    press("График и диагностика")
    shown("operation-1")
    shown("09:00–18:00")
    shown("Следующее окно")
    press("График и диагностика")
    for hidden in ["private-op","PRIVATE-CONTENT"]:
        expect(page.get_by_text(hidden,exact=False)).to_have_count(0)
    for title,staff_id in [("Назначить","a"),("Переназначить","b")]:
        click(title)
        page.locator('select[name=staff]').select_option(staff_id)
        if staff_id=="a":
            shot(85)
        with requested("support"):
            button(title).last.click()
        shown("Назначение сохранено")
    for title,text,submit in [("Ответ клиенту","Здравствуйте","Отправить ответ"),
                              ("Заметка команде","Для команды","Добавить заметку"),
                              ("Закрыть","Готово","Закрыть обращение"),
                              ("Открыть повторно","Уточнение","Открыть повторно")]:
        click(title)
        page.locator("textarea").fill(text)
        number={"Ответ клиенту":86,"Заметка команде":87,"Закрыть":88,"Открыть повторно":89}[title]
        if number==86:
            click("← К обращению")
            click("Заметка команде")
            expect(page.locator("textarea")).to_have_value("")
            click("← К обращению")
            click("Ответ клиенту")
            expect(page.locator("textarea")).to_have_value(text)
        expect(page.locator("[data-audience]")).to_have_attribute("data-audience","team" if number==87 else "author")
        shot(number)
        with requested("support"):
            button(submit).last.click()
        shown(text)
        if title=="Заметка команде":
            expect(page.locator("section.s2-note")).to_contain_text(text)
            assert not any(m["body"]==text for m in extra["messages"])
        if title=="Закрыть":
            expect(button("Ответ клиенту")).to_have_count(0)
    click("Передать")
    page.locator("select[name=target]").select_option("ESCALATED")
    page.locator("select[name=reason]").select_option("TIER2_ESCALATION")
    shot(90)
    click("Передать и снять назначение")
    shown("Обращение передано на вторую линию")
    assert len(keys)==7 and not errors
    click("К очереди")
    click("← Назад")
    shown("Активные пользователи")

    press("Настройки платформы")
    press("Тарифы")
    shown("Найти клиента")
    shot(102)
    press("Сравнение тарифов и квоты")
    shown("Расход")
    test=page.get_by_test_id
    shot(103)
    click("Сравнить")
    comparison=test("plan-comparison")
    comparison.get_by_role("button",name="ENTERPRISE",exact=True).click()
    expect(comparison.locator("tbody td:last-of-type")).to_have_text(["200","100","200","365","Да"])
    shot(104)
    for tier,verb in [("PRO","назначен"),("FREE","изменён")]:
        click("Сменить")
        test("plans-target-tier-select").select_option(tier)
        expect(test("plans-change-btn")).to_be_disabled()
        if tier=="FREE":
            shown("Превышение +8")
            shot(105)
        test("plans-stepup-btn").click()
        test("plans-change-btn").click()
        shown(f"Тестовый тариф {verb} · {tier}")
        expect(test("plans-tier-badge")).to_contain_text(tier)
    test("plans-quota-check-btn").click()
    shown("Лимита не хватит")
    shot(106,test("plans-quota-status"))
    back()
    back()
    back()
    press("Пользователи")
    shown("reader")
    card(candidate)
    click("История обращений")
    shown("TicketOne")
    shot(49)
    click("Служебные заметки обращения")
    shown("Для команды")
    page.get_by_label("Только для команды поддержки").fill("Для карточки")
    shot(50)
    click("Добавить заметку")
    shown("Для карточки")
    shot(51)
    back()
    click("Действия пользователя в журнале")
    shown("Действий пока нет")
    shot(52)
    back()
    click("Тарифы и лимиты")
    shown("10 / 2")
    shown("Тестовый тариф проекта")
    shot(53)
    click("Тестовый тариф проекта")
    test("plans-target-tier-select").select_option("PRO")
    shown("Club")
    shot(54)
    test("plans-stepup-btn").click()
    test("plans-change-btn").click()
    shown("Тестовый тариф изменён · PRO")
    shot(55)
    back()
    shown("10 / 2")
    back()
    shown("Доступ пользователя")
    assert not errors,errors
