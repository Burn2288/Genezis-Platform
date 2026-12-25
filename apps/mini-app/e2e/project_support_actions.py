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
    portal, personal = True, False

    base = 'https://local.invalid/app/'

    now = '2026-01-02T10:00:00Z'
    rights = ['portal.support.read', 'portal.support.team']
    mode = 'ready'
    writes = []

    projection_label = 'График'
    def ticket(key, title, state='OPEN'):
        return dict(ticket_id=key, subject_title=title, kind='GENERAL', body='Первый вопрос',
                    tenant_id=tenant, community_id=community, author_subject_id='private-user',
                    state=state, version=1, messages=[], created_at=now, updated_at=now)

    row = dict(ticket("case1", "Доступ к группе", "ASSIGNED"), author_subject_id="reader",
               assignee_id="private-user", escalated_queue_id=None, can_reply=True, can_note=True,
               escalation_target="ESCALATED")
    tickets = [row]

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
        if path.startswith('/v2/contracts/CR-11.ticket.'):
            q = route.request.post_data_json
            assert q['scope'] == dict(kind='TENANT', tenant_id=tenant)
            data = q['input']
            if path.endswith('.reopen.v1'):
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

    open_support()
    queue = page.get_by_test_id('project-queue')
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
