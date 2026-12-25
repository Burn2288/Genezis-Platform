"""Run after npm run build. Chromium uses only intercepted local responses."""
import re
from contextlib import ExitStack
from shutil import which
from urllib.parse import urlparse

from playwright.sync_api import expect, sync_playwright


def project(tenant, community):
    return dict(project_id=tenant, community_id=community, name='Клуб',
                state='ACTIVE', step='bot',
                version=1, resource_id=None, binding_id=None, links_stale=False)


with sync_playwright() as pw, ExitStack() as cleanup:
    browser = pw.chromium.launch(executable_path=which('chromium'))
    cleanup.callback(browser.close)
    page = browser.new_page(locale='ru-RU', viewport=dict(width=320, height=740))
    cleanup.callback(page.close)
    page.set_default_timeout(5000)
    errors, calls = [], []
    page.on('pageerror', lambda error: errors.append(str(error)))
    page.context.add_cookies([dict(name='genezis_csrf', value='fixture', url='https://local.invalid')])
    tenant, community = 'p4', 'c4'
    portal = personal = False
    sizes = ((384, 590), (320, 740), (1280, 800))
    base = 'https://local.invalid/app/'

    now = '2026-01-02T10:00:00Z'
    rights = ['portal.support.self']
    mode = 'ready'
    writes = []
    queue_rows = []
    availability = []
    saved = {}
    schedule_mode = None
    projection_label = 'Архивный график'
    live_label = 'Вт–Чт 09:15–16:45'
    foreign_label = 'Чужой график'

    def ticket(key, title, state='OPEN'):
        return dict(ticket_id=key, subject_title=title, kind='GENERAL', body='Первый вопрос',
                    tenant_id=tenant, community_id=community, author_subject_id='private-user',
                    state=state, version=1, messages=[], created_at=now, updated_at=now)

    def serve(route):
        path = urlparse(route.request.url).path
        if path.startswith('/app/assets/'):
            return route.fulfill(path='dist/' + path[5:])
        if path.startswith('/app/vendor'):
            return route.fulfill(body='', content_type='application/javascript')
        if path.startswith('/app/'):
            return route.fulfill(path='dist/index.html')
        if path == '/v2/runtime':
            return route.fulfill(json=dict(environment='pilot', ft_operator_profile=True,
                                           capabilities=dict(synthetic_personas=False)))

        def ok(result):
            route.fulfill(json=dict(request_id='test', result=result, correlation_id='fixture'))

        if 'session.read' in path:
            return ok(dict(subject_id='private-user', session_id='private-session',
                           role='member', purpose='STANDARD', version=1, capability_version=1))
        if 'FT.platform.admin' in path:
            return ok(dict(subject_id='private-user', global_owner=False,
                           rights=['registry.read'] if portal else [],
                           spaces=[dict(kind='personal'), dict(kind='platform')]))
        if 'FT.projects' in path:
            assert route.request.post_data_json == dict(op='list')
            return ok(dict(version=1, selected_project_id=tenant, projects=[project(tenant, community)]))
        if 'home.context' in path:
            return ok(dict(subject_id='private-user', active_project_id=tenant, active_community_id=community,
                           projects=[dict(project_id=tenant, community_id=community, name='Читатели',
                                          presentation_role='OWNER' if personal else 'MEMBER', state='ACTIVE', version=1, default_locale='ru')]))
        if 'home.read' in path:
            return ok(dict(community_id=community, name='Читатели', description='', publication_state='PUBLISHED',
                           actions=[], grant=dict(state='NONE'), observation='UNKNOWN',
                           permitted_actions=[dict(command_id='portal.read', resource_id=None)] if portal else []))
        if portal and 'portal.projection' in path and not route.request.post_data_json['input'].get('community_id'):
            # Profile requests have no community scope.
            return route.fulfill(status=403, json={})
        if (personal or portal) and 'portal.projection' in path:
            q = route.request.post_data_json
            assert q['scope']['tenant_id'] == tenant and q['input']['community_id'] == community
            if mode == 'error':
                return route.fulfill(status=500, json={})
            if mode == 'denied':
                return route.fulfill(status=403, json={})
            return ok(dict(permitted_actions=rights, diagnostic_refs=[], redacted_diagnostics=[],
                           subject_id='other' if mode == 'foreign' else 'private-user',
                           tenant_id=tenant, community_id=community, state_version=9,
                           hours=dict(community_id=community, available_now=False, schedule_label=projection_label,
                                      timezone='UTC', response_sla_minutes=83),
                           tickets=tickets, appealable_restrictions=[], op_cases=[], jit_grants=[]))
        if path == '/v2/contracts/FT.support.schedule.v1':
            assert route.request.headers.get('x-contract-version') == '1'
            assert route.request.headers.get('x-contract-manifest') == '2'
            q = route.request.post_data_json
            assert 'portal.support.schedule' in rights and q['idempotency_key']
            assert q['expected_version'] == 0 and q['scope'] == dict(kind='TENANT', tenant_id=tenant)
            assert q['input'] == dict(community_id=community, start='08:30', end='15:00', days=31,
                                      owner_on_duty=True, timezone='UTC+03:00')
            saved.update(q['input'], policy_version=10, window_state='CLOSED', available_now=False,
                         schedule_label='Mo,Tu,We,Th,Fr 08:30–15:00', next_window_start=1800000000,
                         response_sla_minutes=0, non_urgent_notice='')
            return ok(dict(community_id=community, policy_version=10))
        if path == '/v2/contracts/CR-11.ticket.get_availability.v1':
            availability.append(schedule_mode)
            q = route.request.post_data_json
            assert personal and 'portal.support.read' in rights
            assert q['scope'] == dict(kind='TENANT', tenant_id=tenant)
            assert q['input'] == dict(community_id=community)
            if saved:
                return ok(saved)
            if schedule_mode == 'missing':
                return route.fulfill(status=404, json=dict(code='NOT_FOUND', retryable=False))
            if schedule_mode == 'offline':
                return route.fulfill(status=503, json=dict(code='TEMPORARILY_UNAVAILABLE', retryable=True))
            foreign = schedule_mode == 'foreign'
            return ok(dict(community_id='outside' if foreign else community, timezone='UTC',
                           schedule_label=foreign_label if foreign else live_label, available_now=True,
                           response_sla_minutes=97 if foreign else 37, non_urgent_notice=''))
        if path in ('/v2/contracts/CR-11.ticket.list.v1', '/v2/contracts/CR-11.ticket.assign.v1'):
            q = route.request.post_data_json
            assert not personal and portal and 'portal.support.team' in rights
            assert q['scope'] == dict(kind='TENANT', tenant_id=tenant)
            if path.endswith('list.v1'):
                assert q['input'] == dict(view='QUEUE', community_id=community)
                if mode == 'revoked':
                    return route.fulfill(status=403, json=dict(code='FORBIDDEN', retryable=False))
                return ok(dict(view='QUEUE', tenant_id=tenant, community_id=community,
                               assignees=['staff-a', 'staff-b'], tickets=queue_rows))
            row = queue_rows[0]
            assert q['expected_version'] == row['version'] and q['idempotency_key']
            assert q['input'] == dict(ticket_id='project-case', assignee_id='staff-b' if row['version'] == 1 else 'staff-a',
                                      reason_code='TRIAGE_ASSIGNED')
            if mode == 'stale':
                return route.fulfill(status=409, json=dict(code='TICKET_VERSION_CONFLICT', retryable=False))
            row.update(assignee_id=q['input']['assignee_id'], version=row['version']+1, state='ASSIGNED')
            return ok(dict(ticket=row, state_version=12))
        if 'CR-11.ticket.' in path:
            q = route.request.post_data_json
            assert q['scope']['tenant_id'] == tenant and q['idempotency_key']
            data = q['input']
            op = path.split('ticket.')[1].split('.')[0]
            writes.append(op)
            if op == 'create':
                assert q['expected_version'] == 9
                assert data == dict(subject_title='Новая тема', body='Вопрос', kind='GENERAL', community_id=community)
                current = ticket('new', data['subject_title'])
                current.update(body=data['body'])
                tickets.append(current)
            else:
                current = next(t for t in tickets if t['ticket_id'] == data['ticket_id'])
                assert q['expected_version'] == current['version']
                if op == 'reply':
                    assert data['visibility'] == 'PUBLIC' and current['state'] != 'CLOSED'
                else:
                    assert op == 'reopen' and current['state'] == 'CLOSED'
                    current.update(state='OPEN', assignee_id=None, resolution_note=None)
                if mode == 'conflict':
                    current['version'] += 1
                    return route.fulfill(status=409, json=dict(code='TICKET_VERSION_CONFLICT'))
                current['messages'].append(dict(message_id=str(len(writes)), visibility='PUBLIC',
                    author_subject_id='private-user', body=data['body'], created_at=now))
                current['version'] += 1
            return ok(dict(ticket=current, state_version=10))
        if 'preferences.read' not in path:
            calls.append(path)
        route.fulfill(status=403, json={})

    def click(name):
        page.get_by_role('button', name=name, exact=True).click()

    page.route('**/*', serve)
    # Drain in-flight fulfill calls before page, browser and Playwright shut down.
    cleanup.callback(page.unroute_all, behavior='wait')
    page.goto(base)
    page.locator('.ft-project-name').wait_for()
    click('Поддержка')
    main = page.locator('main')
    expect(main).to_contain_text('просмотр истории сейчас недоступны')
    topics = main.locator('summary')
    expect(topics).to_have_count(6)
    for topic in topics.all():
        topic.click()
        assert topic.bounding_box()['height'] >= 48
        expect(main.locator('details[open] p')).to_be_visible()
        assert page.evaluate('document.documentElement.scrollWidth <= innerWidth')
        topic.click()
    click('К проектам')
    page.locator('.ft-project-name').wait_for()
    click('Назад')
    expect(topics).to_have_count(6)
    click('Профиль')
    expect(main).to_contain_text('Вы вошли через Telegram')
    expect(main).to_contain_text('Читатели')
    assert all(word not in main.inner_text() for word in ('private-', 'Платформа', 'p4', 'c4'))
    assert page.evaluate('document.documentElement.scrollWidth <= innerWidth')
    click('Читатели')
    expect(main.locator('h1')).to_have_text('Читатели')
    click('Профиль')
    click('Личное пространство')
    page.locator('.ft-project-name').wait_for()
    assert not calls, calls

    # Active personal FT owner, without portal.read or platform privileges.
    personal = True
    tenant, community = 'ft-project-help', 'ft-community-help'
    for width, height in sizes:
        page.set_viewport_size(dict(width=width, height=height))
        mode = 'ready'
        tickets = [ticket('mine', 'Мой вопрос'),
                   dict(ticket('other', 'Чужой вопрос'), author_subject_id='other'),
                   dict(ticket('outside', 'Другое сообщество'), community_id='outside'),
                   dict(ticket('another', 'Другой проект'), tenant_id='other')]
        page.goto(base)
        page.locator('.ft-project-name').wait_for()
        click('Поддержка')
        expect(page.get_by_test_id('ticket-row-mine')).to_contain_text('Мой вопрос')
        expect(main.locator('[data-testid^="ticket-row-"]')).to_have_count(1)
        expect(main).to_contain_text('Первый вопрос')
        expect(main.get_by_role('button', name='Рабочая панель поддержки')).to_have_count(0)
        expect(topics).to_have_count(6)
        topics.filter(has_text='Как подключить бота?').click()
        expect(main.locator('details[open] p')).to_contain_text('@BotFather')
        assert page.evaluate('document.documentElement.scrollWidth <= innerWidth')
        mode = 'denied'
        with page.expect_response(lambda response: 'portal.projection' in response.url) as denied:
            click('Обновить историю')
        assert denied.value.status == 403
        expect(main).to_contain_text('просмотр истории сейчас недоступны')
        expect(topics).to_have_count(6)
        expect(main).not_to_contain_text('Мой вопрос')
        expect(main).not_to_contain_text('Первый вопрос')
        expect(main.locator('textarea')).to_have_count(0)
        expect(main.get_by_role('button', name='Новое обращение')).to_have_count(0)
        assert not writes, writes
        assert not calls, calls

    personal = False
    tenant, community = 'p4', 'c4'
    portal = True
    page.goto(base)
    click('Профиль')
    main.locator('summary').filter(has_text='Данные профиля и имя').click()
    page.get_by_test_id('profile-view').wait_for()
    expect(main).to_contain_text('Платформа администратора')
    for width, height in sizes:
        page.set_viewport_size(dict(width=width, height=height))
        rights = ['portal.support.self']
        mode = 'ready'
        writes.clear()
        past = ticket('past', 'Помощь с группой', 'CLOSED')
        past['messages'] = [dict(message_id=v, author_subject_id='staff', visibility=v,
                                 body=text, created_at=now) for v, text in
                            [('PUBLIC', 'Ответ поддержки'), ('INTERNAL', 'Скрытая заметка')]]
        tickets = [past, dict(past, ticket_id='foreign', author_subject_id='other', subject_title='Чужое')]
        tickets.extend(ticket(str(n), 'ДлиннаяТема' * 12) for n in range(8))
        click('Поддержка')
        expect(page.get_by_test_id('ticket-row-past')).to_contain_text('Помощь с группой')
        expect(main).to_contain_text('Ответ поддержки')
        assert all(word not in main.inner_text() for word in ('Скрытая', 'Чужое', 'private-', 'CLOSED'))
        assert page.evaluate('document.documentElement.scrollWidth <= innerWidth')
        page.get_by_label('Почему вопрос ещё не решён?').fill('Остался вопрос')
        click('Открыть снова')
        expect(main).to_contain_text('Остался вопрос')
        answer = page.get_by_label('Ваш ответ')
        answer.fill('Дополнение')
        mode = 'conflict'
        click('Отправить ответ')
        expect(main.get_by_role('alert')).to_contain_text('Проверьте историю')
        expect(answer).to_have_value('Дополнение')
        mode = 'ready'
        click('Отправить ответ')
        expect(main).to_contain_text('Дополнение')
        expect(answer).to_have_value('')
        click('Новое обращение')
        main.get_by_label('Тема', exact=True).fill('Новая тема')
        main.get_by_label('Сообщение', exact=True).fill('Вопрос')
        assert page.evaluate('document.documentElement.scrollWidth <= innerWidth')
        click('Отправить обращение')
        expect(page.get_by_test_id('ticket-row-new')).to_have_attribute('aria-pressed', 'true')
        assert writes == ['reopen', 'reply', 'reply', 'create']
        rights = ['portal.support.read']
        tickets = []
        click('Обновить историю')
        expect(main).to_contain_text('У вас пока нет обращений')
        assert not main.locator('textarea').count()
        expect(main.get_by_test_id('project-queue')).to_have_count(0)
        rights = ['portal.support.team', 'portal.support.read']
        click('Обновить историю')
        if width == 320:
            queue_rows = [dict(ticket('project-case', 'Запрос участника'), author_subject_id='other',
                               assignee_id=None, kind='GENERAL')]
            queue = main.get_by_test_id('project-queue')
            refresh = queue.get_by_role('button', name=re.compile('Очередь проекта'))
            refresh.click()
            expect(queue).to_contain_text('Запрос участника')
            picker = queue.get_by_label('Выберите сотрудника')
            expect(picker.locator('option')).to_have_count(3)
            picker.select_option('staff-b')
            queue.get_by_test_id('ticket-assign-btn').click()
            expect(queue).to_contain_text('Назначение сохранено')
            expect(queue).to_contain_text('Ответственный · staff-b')
            assert page.evaluate('document.documentElement.scrollWidth <= innerWidth')
            queue.get_by_label('Назначение', exact=True).select_option('no')
            expect(queue).not_to_contain_text('Запрос участника')
            queue.get_by_label('Назначение', exact=True).select_option('yes')
            mode = 'stale'
            picker.select_option('staff-a')
            queue.get_by_test_id('ticket-assign-btn').click()
            expect(queue).to_contain_text('Обращение изменилось')
            expect(queue).not_to_contain_text('Назначение сохранено')
            mode = 'ready'
            refresh.click()
            picker.select_option('staff-a')
            queue.get_by_test_id('ticket-assign-btn').click()
            expect(queue).to_contain_text('Ответственный · staff-a')
            mode = 'revoked'
            refresh.click()
            expect(queue).to_contain_text('Доступ к очереди')
            expect(queue).not_to_contain_text('Запрос участника')
            mode = 'ready'
            print('PASS corporate queue, assignment, CAS conflict, reassignment and revocation')
        click('Рабочая панель поддержки')
        page.get_by_test_id('ticket-kind-select').wait_for()
        click('Мои обращения')
        mode = 'error'
        click('Обновить историю')
        expect(main).to_contain_text('Не удалось загрузить обращения')
        mode = 'ready'
        click('Повторить попытку')
        click('Рабочая панель поддержки')
        click('Мои обращения')
        for mode in ('foreign', 'denied'):
            click('Обновить историю')
            expect(topics).to_have_count(6)
            if mode == 'foreign':
                click('Профиль')
                mode = 'ready'
                click('Поддержка')
        if width != sizes[-1][0]:
            click('Профиль')

    # The personal schedule is a separate, explicitly requested CR-11 read.
    assert not availability, availability
    personal, portal = True, False
    tenant, community = 'ft-project-help', 'ft-community-help'
    mode, tickets = 'ready', []
    schedule = main.get_by_test_id('support-schedule')
    opener = main.get_by_test_id('support-schedule-open')

    def open_help():
        page.goto(base)
        page.locator('.ft-project-name').wait_for()
        click('Поддержка')
        expect(main).to_contain_text('У вас пока нет обращений')
        page.wait_for_load_state('networkidle')
        assert not availability, availability
        expect(main).not_to_contain_text(projection_label)

    def check_source():
        expect(main).not_to_contain_text(projection_label)
        expect(main).not_to_contain_text(foreign_label)
        expect(schedule).not_to_contain_text(re.compile(r'\b(?:83|97)\b'))
        assert page.evaluate('document.documentElement.scrollWidth <= innerWidth')

    for width, height in sizes:
        page.set_viewport_size(dict(width=width, height=height))
        rights = ['portal.support.self']
        open_help()
        expect(opener).to_have_count(0)

        rights = ['portal.support.read', 'portal.support.self']
        for schedule_mode in ('foreign', 'offline', 'missing'):
            open_help()
            if schedule_mode == 'offline':
                click('Новое обращение')
                draft = main.locator("form textarea")
                expect(draft).to_have_accessible_name("Сообщение")
                draft.fill('Черновик без отправки')
            expect(schedule).to_be_visible()
            expect(schedule.get_by_test_id('support-schedule-open')).to_be_visible()
            box = opener.bounding_box()
            assert box['height'] >= 48 and abs(box['width'] - schedule.bounding_box()['width']) <= 1
            assert opener.evaluate("el => parseFloat(getComputedStyle(el).columnGap) >= 8")
            expect(schedule).not_to_contain_text(live_label)
            check_source()
            assert not availability
            opener.click()
            page.wait_for_load_state('networkidle')
            assert availability == [schedule_mode], availability
            check_source()
            if schedule_mode in ('foreign', 'offline'):
                first = schedule_mode
                expect(schedule).not_to_contain_text('График не указан')
                expect(main).not_to_contain_text('outside')
                retry = schedule.get_by_role('button', name=re.compile('повтор', re.I))
                expect(retry).to_be_visible()
                schedule_mode = 'ready'
                retry.click()
                expect(schedule).to_contain_text(live_label)
                expect(schedule).to_contain_text(re.compile(r'\b37\b'))
                assert availability == [first, 'ready'], availability
                if first == 'offline':
                    expect(draft).to_have_value('Черновик без отправки')
            else:
                expect(schedule).to_contain_text('График не указан')
                expect(schedule).not_to_contain_text(live_label)
            check_source()
            availability.clear()
        print('PASS personal support schedule', width)

    rights.append('portal.support.schedule')
    open_help()
    opener.click()
    schedule.get_by_label('Начало').fill('08:30')
    schedule.locator('select').select_option('UTC+03:00')
    schedule.get_by_label('Я дежурю в эти часы').check()
    schedule.get_by_text('Сохранить график').click()
    expect(schedule).to_contain_text('Следующее открытие (местное время)')
    expect(schedule).to_contain_text('Пн–Пт 08:30–15:00 · UTC+03:00')
    expect(schedule).not_to_contain_text('Mo,Tu,We,Th,Fr')
    assert len(availability) == 2
    availability.clear()
    rights.remove('portal.support.schedule')
    open_help()
    opener.click()
    expect(schedule).to_contain_text('Пн–Пт 08:30–15:00 · UTC+03:00')
    expect(schedule).to_contain_text('Сейчас вне рабочего времени')
    expect(schedule.locator('form')).to_have_count(0)
    check_source()
    saved.update(days=69, schedule_label='Mo,We,Su 08:30–15:00')
    opener.click()
    expect(schedule).to_contain_text('Пн, Ср, Вс 08:30–15:00 · UTC+03:00')
    print('PASS owner write, readback and localized read-only schedule')

assert not calls, calls
assert not errors, errors
print('PASS personal help, ticket history, reopen, conflict, reply, create, roles and denial at 384x590, 320x740 and 1280x800')
