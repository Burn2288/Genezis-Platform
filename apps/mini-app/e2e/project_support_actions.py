"""Run after npm run build. Chromium uses only intercepted local responses."""
import re
import sys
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
    portal, personal = True, False

    base = 'https://local.invalid/app/'

    now = '2026-01-02T10:00:00Z'
    rights = ['portal.support.read', 'portal.support.team']
    mode = "ready"
    queue_allowed = False
    candidates = ['private-user', 'second']
    writes = []
    review_attempts = []
    basis = dict(restriction_id="own", resource_id="group", kind="MANUAL", reason_code="FLOOD")

    projection_label = 'График'
    def ticket(key, title, state='OPEN'):
        return dict(ticket_id=key, subject_title=title, kind='GENERAL', body='Первый вопрос',
                    tenant_id=tenant, community_id=community, author_subject_id='private-user',
                    state=state, version=1, messages=[], created_at=now, updated_at=now)

    row = dict(ticket("case1", "Доступ к группе", "ASSIGNED"), author_subject_id="reader",
               assignee_id="private-user", escalated_queue_id=None, can_reply=True, can_note=True,
               escalation_target="ESCALATED")
    tickets = [row]
    restrictions = []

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
            selected = project(tenant, community)
            if personal:
                selected.update(connection_assurance='DEVICE_ED25519_V1', authority_version=1, project_session_linked=True)
            return ok(dict(version=1, selected_project_id=tenant, projects=[selected]))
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
            return ok(dict(**({"project_queue_available":queue_allowed} if personal else {}),
                           permitted_actions=rights, diagnostic_refs=[], redacted_diagnostics=[],
                           subject_id='other' if mode == 'foreign' else 'private-user',
                           tenant_id=tenant, community_id=community, state_version=9,
                           hours=dict(community_id=community, available_now=False, schedule_label=projection_label,
                                      timezone='UTC', response_sla_minutes=83),
                           tickets=[t for t in tickets if t["author_subject_id"] == "private-user"] if personal else tickets, appealable_restrictions=restrictions, op_cases=[], jit_grants=[]))
        if path == '/v2/contracts/CR-11.appeal.review.v1':
            q = route.request.post_data_json
            assert q['scope'] == dict(kind='TENANT', tenant_id=tenant)
            assert q['input'] == dict(ticket_id='appeal', decision='UPHOLD', reason_code='Проверено')
            assert q['expected_version'] == row['version'] and q['idempotency_key']
            review_attempts.append(q['expected_version'])
            if personal and len(review_attempts) == 1:
                row.update(version=3)
                return route.fulfill(status=409, json=dict(code='VERSION_CONFLICT', retryable=False))
            row.update(version=row['version']+1, appeal_decision='UPHOLD', appeal_reason_code='Проверено', can_review=False)
            writes.append('REVIEW')
            return ok(dict(ticket=row, restriction=restrictions[0], state_version=21))
        if path.startswith('/v2/contracts/CR-11.ticket.'):
            q = route.request.post_data_json
            assert q['scope'] == dict(kind='TENANT', tenant_id=tenant)
            data = q['input']
            if path.endswith('.create.v1'):
                assert q['idempotency_key'] and q['expected_version'] == 9
                assert data['community_id'] == community
                if data['kind'] == 'COMPLAINT':
                    assert 'restriction_id' not in data
                else:
                    assert data['kind'] == 'APPEAL' and data['restriction_id'] == 'own'
                    restrictions[0]['appeal_ticket_id'] = 'appeal'
                created = dict(ticket(data['kind'].lower(), data['subject_title']), kind=data['kind'],
                               body=data['body'], restriction_id=data.get('restriction_id'))
                tickets.append(created)
                writes.append(data['kind'])
                return ok(dict(ticket=created, state_version=20))
            if path.endswith('.reopen.v1'):
                if personal:
                    assert queue_allowed and row['can_reopen']
                    row['can_reopen'] = False
                assert q['expected_version'] == row['version'] and q['idempotency_key']
                assert row['state'] == 'CLOSED' and data == dict(ticket_id='case1', body='Нужна проверка')
                row['messages'].extend([
                    dict(message_id='outcome', visibility='PUBLIC', author_subject_id='staff',
                         body=row['resolution_note'], created_at=now),
                    dict(message_id='again', visibility='PUBLIC', author_subject_id='private-user',
                         body=data['body'], created_at=now)])
                row.update(state='OPEN', version=row['version']+1, assignee_id=None, resolution_note=None)
                writes.append('REOPEN')
                return ok(dict(ticket=row, state_version=15))
            if personal:
                assert queue_allowed
                if path.endswith('.list.v1'):
                    assert data == dict(view='QUEUE', community_id=community)
                    return ok(dict(tenant_id=tenant, community_id=community, tickets=tickets,
                               assignees=candidates + ([row['author_subject_id']] if '--assignees' in sys.argv and candidates else []), view='QUEUE'))
                assert q['expected_version'] == row['version'] and q['idempotency_key']
                if path.endswith('.link_diagnostic.v1'):
                    assert data == dict(ticket_id='case1', operation_id='op-safe')
                    assert route.request.headers['x-csrf-token'] == 'fixture'
                    assert row['diagnostic_operations'] == ['op-safe']
                    ref = dict(operation_id='op-safe', diagnostic_ref_id='ref-safe', visibility='OP_REDACTED')
                    row.update(version=row['version']+1, linked_diagnostics=[ref], diagnostic_operations=[])
                    writes.append('LINK')
                    return ok(dict(ticket=row, diagnostic_ref=ref, state_version=21))
                if path.endswith('.assign.v1'):
                    target = 'private-user' if not writes else 'second'
                    assert data == dict(ticket_id='case1', assignee_id=target, reason_code='TRIAGE_ASSIGNED')
                    row.update(version=row['version']+1, state='ASSIGNED', assignee_id=target)
                    writes.append(target)
                    return ok(dict(ticket=row, state_version=12))
                if path.endswith('.escalate.v1'):
                    assert data == dict(ticket_id='case1', target_queue_id='ESCALATED',
                                        reason_code='COMPLEX_PERMISSION_CHECK')
                    row.update(state='OPEN', escalated_queue_id='ESCALATED', escalation_target=None,
                               version=row['version']+1, assignee_id=None, can_close=True)
                    writes.append('ESCALATED')
                    return ok(dict(ticket=row, state_version=15))
                if path.endswith('.close.v1'):
                    assert data == dict(ticket_id='case1', resolution_note='Права проверены')
                    row.update(state='CLOSED', version=row['version']+1, resolution_note=data['resolution_note'],
                               can_close=False, can_reply=False, can_note=False, can_reopen=True)
                    writes.append('CLOSE')
                    return ok(dict(ticket=row, state_version=16))
                assert path.endswith('.reply.v1')
                internal = 'PUBLIC' in writes
                visibility = 'INTERNAL' if internal else 'PUBLIC'
                body = 'Служебная запись' if internal else 'Ответ проекта'
                assert data == dict(ticket_id='case1', visibility=visibility, body=body)
                message_id = 'm-' + visibility
                row['messages'].append(dict(message_id=message_id, visibility=visibility,
                    author_subject_id='private-user', body=body, created_at=now))
                row.update(version=row['version']+1, can_note=True, escalation_target='ESCALATED')
                writes.append(visibility)
                return ok(dict(ticket=row, message_id=message_id, state_version=10+row['version']))
            assert 'portal.support.team' in rights
            if path.endswith('.list.v1'):
                assert data == dict(view='QUEUE', community_id=community)
                return ok(dict(tenant_id=tenant, community_id=community, tickets=tickets,
                               assignees=[], view='QUEUE'))
            assert q['idempotency_key'] and q['expected_version'] == row['version']
            assert data['ticket_id'] == 'case1'
            if path.endswith('.close.v1'):
                assert data == dict(ticket_id='case1', resolution_note='Права проверены')
                row.update(version=5, state='CLOSED', resolution_note=data['resolution_note'],
                           can_close=False, can_reply=False, can_note=False, can_reopen=False)
                writes.append('CLOSE')
                return ok(dict(ticket=row, state_version=14))
            if path.endswith('.reply.v1'):
                visibility, body = [('PUBLIC', 'Доступ открыт'), ('INTERNAL', 'Служебная запись')][len(writes)]
                assert data == dict(ticket_id='case1', visibility=visibility, body=body)
                message_id = 'msg-' + str(row['version'])
                row['messages'].append(dict(message_id=message_id, visibility=visibility,
                    author_subject_id='private-user', body=body, created_at=now))
                row['version'] += 1
                writes.append(visibility)
                return ok(dict(ticket=row, message_id=message_id, state_version=10+len(writes)))
            assert path.endswith('.escalate.v1')
            assert data == dict(ticket_id='case1', target_queue_id='ESCALATED',
                                reason_code='COMPLEX_PERMISSION_CHECK')
            row.update(version=4, assignee_id=None, state='OPEN', escalated_queue_id='ESCALATED',
                       escalation_target=None, can_close=True)
            writes.append('ESCALATED')
            return ok(dict(ticket=row, state_version=13))
        if 'preferences.read' not in path:
            calls.append(path)
        return route.fulfill(status=403, json={})

    page.route('**/*', serve)
    cleanup.callback(page.unroute_all, behavior='wait')

    def open_support():
        page.goto(base)
        page.get_by_role('button', name='Профиль', exact=True).click()
        expect(page.locator('main')).to_contain_text('Читатели')
        page.get_by_role('button', name='Поддержка', exact=True).click()

    queue = page.get_by_test_id('project-queue')
    if '--appeal-link' in sys.argv:
        personal = True
        tenant, community = 'ft-project-owner', 'personal-community'
        rights = ['portal.support.self']
        tickets = []
        open_support()
        appeal = page.get_by_role('button', name='Обжаловать ограничение', exact=True)
        appeal.click()
        expect(page.get_by_text('Нет доступных ограничений', exact=False)).to_be_visible()
        submit = page.get_by_role('button', name='Отправить обращение')
        expect(submit).to_be_disabled()
        assert not writes
        own = dict(restriction_id='own', tenant_id=tenant, community_id=community, subject_id='private-user',
                   kind='MANUAL', resource_id='group', status='ACTIVE', appeal_ticket_id=None, created_at=now)
        restrictions.extend([own, dict(own, restriction_id='other', subject_id='other'),
                             dict(own, restriction_id='foreign', community_id='other'),
                             dict(own, restriction_id='lifted', status='LIFTED')])
        open_support()
        appeal.click()
        picker = page.get_by_label('Ваше ограничение')
        expect(picker.locator('option')).to_have_count(2)
        picker.select_option('own')
        page.get_by_label('Тема', exact=True).fill('Проверка меры')
        page.get_by_label('Сообщение', exact=True).fill('Прошу проверить')
        submit.click()
        expect(page.get_by_role('heading', name='Проверка меры', exact=True)).to_be_visible()
        appeal.click()
        expect(page.get_by_role('button', name=re.compile('Дополнить апелляцию'))).to_be_visible()
        expect(submit).to_be_disabled()
        queue_allowed = True
        row = dict(ticket('case1', 'Вопрос читателя'), author_subject_id='reader', linked_diagnostics=[])
        tickets.append(row)
        open_support()
        refresh = queue.get_by_role('button', name=re.compile('Очередь проекта'))
        refresh.click()
        expect(queue).to_contain_text('Вопрос читателя')
        choice = queue.get_by_label('Операция диагностики')
        expect(choice).to_have_count(0)
        row['diagnostic_operations'] = ['op-safe']
        refresh.click()
        choice.select_option('op-safe')
        queue.get_by_role('button', name='Связать диагностику с обращением').click()
        expect(queue).to_contain_text('Диагностика привязана')
        expect(queue).to_contain_text('Связанная операция · op-safe')
        expect(choice).to_have_count(0)
        assert writes == ['APPEAL', 'LINK'] and not errors, (writes, errors)
        print('PASS appeal eligibility, duplicate prevention and scoped diagnostic link at 320px')
        sys.exit(0)
    if '--personal-queue' in sys.argv or '--assignees' in sys.argv:
        personal = True
        tenant, community = 'ft-project-owner', 'personal-community'
        rights = ['portal.support.self', 'portal.support.read']
        row = dict(ticket('case1', 'Вопрос читателя'), author_subject_id='reader',
                   assignee_id=None, can_reply=True)
        tickets = [row]
        open_support()
        expect(page.locator('body')).to_contain_text('Мои обращения')
        expect(queue).to_have_count(0)
        queue_allowed = True
        page.evaluate("document.dispatchEvent(new Event('visibilitychange'))")
        queue.get_by_role('button', name=re.compile('Очередь проекта')).click()
        picker = queue.get_by_label('Выберите сотрудника')
        assign = queue.get_by_test_id('ticket-assign-btn')

        def check_candidates(expected):
            expect(picker).to_be_visible()
            assert picker.locator('option:enabled').evaluate_all(
                '(options) => options.map(o => o.value)') == expected
            for control in (picker, assign):
                control.scroll_into_view_if_needed()
                box = control.bounding_box()
                assert box and 0 <= box['x'] and box['x'] + box['width'] <= 320, box

        check_candidates(candidates)
        queue.get_by_role('button', name='Взять в работу').click()
        expect(queue).to_contain_text('Ответственный · Вы')
        expect(queue.get_by_role('button', name='Взять в работу')).to_have_count(0)
        check_candidates(['second'])
        picker.select_option('second')
        queue.get_by_role('button', name='Сменить ответственного').click()
        expect(queue).to_contain_text('Ответственный · second')
        check_candidates(['private-user'])
        if '--assignees' in sys.argv:
            candidates.clear()
            queue.get_by_role('button', name=re.compile('Очередь проекта')).click()
            expect(queue).to_contain_text('Нет доступных кандидатов')
            expect(picker).to_have_count(0)
            expect(assign).to_have_count(0)
            assert writes == ['private-user', 'second'] and not errors, (writes, errors)
            print('PASS server candidates, reassignment, empty list and control bounds at 320px')
            sys.exit(0)
        queue.get_by_label('Ответ автору').fill('Ответ проекта')
        queue.get_by_role('button', name='Ответить автору').click()
        expect(queue).to_contain_text('Ответ сохранён')
        expect(queue).to_contain_text('Ответ проекта')
        expect(queue.get_by_role('heading', name='Переписка')).to_be_visible()
        queue.get_by_label('Внутренняя заметка').fill('Служебная запись')
        queue.get_by_role('button', name='Сохранить только для команды').click()
        expect(queue).to_contain_text('Только команде · Служебная запись')
        queue.get_by_label('Очередь проекта для передачи').select_option('ESCALATED')
        queue.get_by_label('Причина передачи').select_option('COMPLEX_PERMISSION_CHECK')
        queue.get_by_role('button', name='Передать и снять назначение').click()
        expect(queue).to_contain_text('Вторая линия проекта')
        expect(queue).to_contain_text('Ответственный · Не назначен')
        queue.get_by_label('Итог для автора обращения').fill('Права проверены')
        queue.get_by_role('button', name='Сохранить итог и закрыть').click()
        expect(queue).to_contain_text('Итог · Права проверены')
        expect(queue.get_by_label('Внутренняя заметка')).to_have_count(0)
        queue.get_by_label('Почему вопрос ещё не решён?').fill('Нужна проверка')
        queue.get_by_role('button', name='Открыть снова').click()
        expect(queue).to_contain_text('Обращение открыто снова')
        expect(queue).to_contain_text('Видно автору · Права проверены')
        expect(queue).to_contain_text('Видно автору · Нужна проверка')
        restrictions.append(dict(restriction_id='own', tenant_id=tenant, community_id=community,
                                 subject_id='reader', appeal_ticket_id='appeal'))
        row = dict(ticket('appeal', 'Проверка ограничения', 'ASSIGNED'), kind='APPEAL',
                   author_subject_id='reader', assignee_id='private-user', restriction_id='own',
                   version=2, can_review=True, review_basis=basis)
        tickets.append(row)
        queue.get_by_role('button', name=re.compile('Очередь проекта')).click()
        expect(queue).to_contain_text('Основание ограничения · FLOOD')
        queue.get_by_label('Решение по апелляции').select_option('UPHOLD')
        queue.get_by_label('Основание решения').fill('Проверено')
        queue.get_by_role('button', name='Сохранить решение').click()
        expect(queue).to_contain_text('подтвердите решение снова')
        expect(queue.get_by_label('Решение по апелляции')).to_have_value('UPHOLD')
        expect(queue.get_by_label('Основание решения')).to_have_value('Проверено')
        assert review_attempts == [2] and 'REVIEW' not in writes
        queue.get_by_role('button', name='Сохранить решение').click()
        expect(queue).to_contain_text('Решение сохранено')
        expect(queue.get_by_label('Решение по апелляции')).to_have_count(0)
        assert review_attempts == [2, 3]
        queue_allowed = False
        page.evaluate("document.dispatchEvent(new Event('visibilitychange'))")
        expect(page.locator('body')).to_contain_text('Мои обращения')
        expect(queue).to_have_count(0)
        expect(page.locator('body')).not_to_contain_text('Вопрос читателя')
        assert writes == ['private-user', 'second', 'PUBLIC', 'INTERNAL', 'ESCALATED', 'CLOSE', 'REOPEN', 'REVIEW'] and not errors, (writes,errors)
        print('PASS scoped project queue, self-assignment, reply, note, escalation, closure, reopen, appeal and revocation')
        sys.exit(0)
    open_support()
    queue.get_by_role('button', name=re.compile('Очередь проекта')).click()
    queue.get_by_label('Ответ автору').fill('Доступ открыт')
    queue.get_by_label('Внутренняя заметка').fill('Черновик')
    queue.get_by_role('button', name='Ответить автору').click()
    expect(queue).to_contain_text('Ответ сохранён')
    expect(queue).to_contain_text('Доступ открыт')
    queue.get_by_label('Внутренняя заметка').fill('Служебная запись')
    queue.get_by_role('button', name='Сохранить только для команды').click()
    expect(queue).to_contain_text('Внутренняя заметка сохранена')
    expect(queue).to_contain_text('Только команде · Служебная запись')
    queue.get_by_label('Очередь проекта для передачи').select_option('ESCALATED')
    queue.get_by_label('Причина передачи').select_option('COMPLEX_PERMISSION_CHECK')
    queue.get_by_role('button', name='Передать и снять назначение').click()
    expect(queue).to_contain_text('Обращение передано на вторую линию')
    expect(queue).to_contain_text('Ответственный · Не назначен')
    expect(queue).to_contain_text('Открыто')
    expect(queue.get_by_label('Причина передачи')).to_have_count(0)
    assert page.evaluate('document.documentElement.scrollWidth <= innerWidth')
    queue.get_by_label('Итог для автора обращения').fill('Права проверены')
    queue.get_by_role('button', name='Сохранить итог и закрыть').click()
    expect(queue).to_contain_text('Обращение закрыто')
    expect(queue).to_contain_text('Итог · Права проверены')
    expect(queue.get_by_label('Ответ автору')).to_have_count(0)
    expect(queue.get_by_role('button', name='Открыть снова')).to_have_count(0)
    # Deliberately over-inclusive fixture to check client-side author isolation.
    rights = ['portal.support.read', 'portal.support.self']
    row['author_subject_id'] = 'private-user'
    open_support()
    expect(queue).to_have_count(0)
    expect(page.locator('main')).to_contain_text('Доступ открыт')
    expect(page.locator('main')).not_to_contain_text('Служебная запись')
    expect(page.locator('main')).to_contain_text('Права проверены')
    expect(page.get_by_label('Почему вопрос ещё не решён?')).to_have_count(0)
    row['can_reopen'] = True
    open_support()
    page.get_by_label('Почему вопрос ещё не решён?').fill('Нужна проверка')
    page.get_by_role('button', name='Открыть снова', exact=True).click()
    expect(page.get_by_label('Ваш ответ')).to_be_visible()
    expect(page.locator('main')).to_contain_text('Права проверены')
    expect(page.locator('main')).to_contain_text('Нужна проверка')
    expect(page.locator('main')).not_to_contain_text('Служебная запись')
    assert writes == ['PUBLIC', 'INTERNAL', 'ESCALATED', 'CLOSE', 'REOPEN'] and not calls and not errors, (writes, calls, errors)
    print('PASS project reply, internal note, escalation, close, reopen, history and author isolation at 320px')

    tickets.clear()
    open_support()
    main = page.locator('main')

    def compose(category):
        main.get_by_role('button', name='Новое обращение', exact=True).click()
        main.get_by_label('Что случилось?').select_option(category)

    def submit(title):
        main.get_by_label('Тема', exact=True).fill(title)
        main.get_by_label('Сообщение', exact=True).fill('Прошу проверить')
        main.get_by_role('button', name='Отправить обращение').click()
        expect(main.get_by_role('heading', name=title, exact=True)).to_be_visible()

    compose('APPEAL')
    expect(main).to_contain_text('Нет доступных ограничений')
    expect(main.get_by_role('button', name='Отправить обращение')).to_be_disabled()
    main.get_by_label('Что случилось?').select_option('COMPLAINT')
    submit('Нарушение правил')
    expect(main).to_contain_text('Жалоба · Нарушение правил')
    own = dict(restriction_id='own', tenant_id=tenant, community_id=community, subject_id='private-user',
               kind='MANUAL', resource_id='group', status='ACTIVE', appeal_ticket_id=None, created_at=now)
    restrictions.extend([own, dict(own, restriction_id='other', subject_id='other'),
                         dict(own, restriction_id='foreign', community_id='other'),
                         dict(own, restriction_id='lifted', status='LIFTED')])
    open_support()
    compose('APPEAL')
    picker = main.get_by_label('Ваше ограничение')
    expect(picker.locator('option')).to_have_count(2)
    picker.select_option('own')
    submit('Проверка ограничения')
    compose('APPEAL')
    main.get_by_role('button', name=re.compile('Дополнить апелляцию')).click()
    expect(main).to_contain_text('Ожидает решения')
    row = tickets[-1]
    restrictions[0]['subject_id'] = 'reader'
    row.update(author_subject_id='reader', assignee_id='private-user', can_review=True, review_basis=basis,
               version=2, state='ASSIGNED')
    rights = ['portal.support.read', 'portal.support.team', 'portal.support.appeal']
    open_support()
    queue.get_by_role('button', name=re.compile('Очередь проекта')).click()
    queue.get_by_label('Решение по апелляции').select_option('UPHOLD')
    queue.get_by_label('Основание решения').fill('Проверено')
    queue.get_by_role('button', name='Сохранить решение').click()
    expect(queue).to_contain_text('Решение сохранено')
    expect(queue).to_contain_text('Исполнение меры проверяется отдельно')
    assert writes[-3:] == ['COMPLAINT', 'APPEAL', 'REVIEW'] and not calls and not errors, (writes, calls, errors)
    print('PASS complaint, no invented measures, scoped appeal, duplicate prevention and review')
