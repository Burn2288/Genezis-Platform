"""Directory lookup. Run after npm run build. No external requests."""
from shutil import which
from urllib.parse import urlparse
from playwright.sync_api import expect, sync_playwright


def user(subject, **fields):
    return dict(subject_id=subject, global_owner=False, admin_status=None, version=0, **fields)


telegram_id = '9007199254740993'
rows = [user('subj-tg-' + telegram_id, participation=dict(
    items=[dict(id='other', name='Клуб', role='MODERATOR')], more=False)), user('legacy')]
calls = []
support = True
audit = denied = False
notes = ["Только сотрудникам"]


def serve(route):
    path = urlparse(route.request.url).path
    if path.startswith('/app/assets/'):
        return route.fulfill(path='dist/' + path[5:])
    if path.startswith('/app/vendor'):
        return route.fulfill(body='', content_type='application/javascript')
    if path == '/app/':
        return route.fulfill(path='dist/index.html')
    if path == '/v2/runtime':
        return route.fulfill(json=dict(environment='pilot', ft_operator_profile=True,
                                       capabilities=dict(synthetic_personas=False)))
    if 'session.read' in path:
        return route.fulfill(json=dict(request_id='session', result=dict(
            subject_id='reader', session_id='session', role='admin',
            purpose='STANDARD', version=1, capability_version=1)))
    if 'home.context' in path:
        return route.fulfill(json=dict(request_id='home', result=dict(projects=[])))
    if path.endswith('/CR-11.ticket.reply.v1'):
        req = route.request.post_data_json
        assert req['input'] == dict(ticket_id='t1', visibility='INTERNAL', body='Проверено')
        assert req['expected_version'] == 1 and req['idempotency_key']
        notes.append(req['input']['body'])
        ticket = dict(ticket_id='t1', tenant_id='own', version=2, messages=[
            dict(message_id='m2', visibility='INTERNAL', body=notes[-1], author_subject_id='reader')])
        return route.fulfill(json=dict(request_id=req['request_id'], result=dict(ticket=ticket, message_id='m2')))
    if path != '/v2/contracts/FT.platform.admin.v1':
        return route.fulfill(status=403, json={})
    body = route.request.post_data_json
    op = body['operation']
    calls.append(op)
    matches = rows if not body.get('q') else [
        row for row in rows if row['subject_id'] == 'subj-tg-' + body['q']]
    if 'name_query' in body:
        assert 'q' not in body and body['limit'] == 10
        matches = [dict(rows[0], display_name='Елена')] if body['name_query'] == 'елен' else []
    if 'tickets_offset' in body:
        assert body['q'] == telegram_id
        ticket = dict(id='t1', project='own', title='Помощь', state='OPEN', updated=1700000000)
        matches = [dict(matches[0], tickets=dict(offset=0, next_offset=None, items=[ticket]))]
    if 'note_ticket' in body:
        assert body['q'] == telegram_id and body['note_ticket'] == 't1'
        if denied:
            return route.fulfill(status=403, json={})
        matches = [dict(matches[0], staff_notes=dict(ticket='t1', project='own',
            version=len(notes), notes=notes, can_note=len(notes)==1))]
    result = {
        'context': dict(subject_id='reader', global_owner=False, support_available=support,
                        rights=['registry.read'] + (['audit.read'] if audit else []), spaces=[dict(kind='personal'), dict(kind='platform')]),
        'list': dict(owner_id='owner', admins=[]),
        'users': dict(items=matches, total=len(matches), offset=0, limit=body.get("limit", 10), next_offset=None),
    }[op]
    return route.fulfill(json=dict(request_id=body['request_id'], result=result))


with sync_playwright() as pw:
    browser = pw.chromium.launch(executable_path=which('chromium'))
    def enter(via_personal=False):
        page = browser.new_page(locale='ru-RU', viewport={'width': 320, 'height': 700})
        page.set_default_timeout(4000)
        page.route('**/*', serve)
        page.context.add_cookies([dict(name='genezis_csrf', value='fixture', url='https://local.invalid')])
        page.goto('https://local.invalid/app/')
        if via_personal:
            page.get_by_role('button', name='Личное пространство').click()
            page.get_by_test_id('workspace-choice').click()
            expect(page.get_by_role('heading', name='Выберите пространство')).to_be_visible()
        page.get_by_text('Платформа администратора').click()
        page.get_by_role('button', name='Пользователи платформы', exact=True).click()
        return page

    page = enter()
    page.get_by_label('По опубликованному имени').check()
    for q in ['@hidden', 'елен']:
        page.locator('.at-user-search').fill(q)
        page.get_by_role('button', name='Найти', exact=True).click()
        expect(page.locator('.at-user-search')).to_be_enabled()
        expect(page.locator('button.at-link').filter(has_text=telegram_id)).to_have_count(int(q == 'елен'))
    page.locator('button.at-link').filter(has_text='Елена').click()
    page.get_by_role('button', name='История обращений', exact=True).click()
    show = page.get_by_role('button', name='Служебные заметки обращения', exact=True)
    show.click()
    expect(page.get_by_text(notes[0], exact=True)).to_be_visible()
    page.get_by_label('Только для команды поддержки').fill('Проверено')
    save = page.get_by_role('button', name='Добавить заметку', exact=True)
    save.click()
    expect(page.get_by_text('Проверено', exact=True)).to_be_visible()
    expect(save).to_have_count(0)
    denied = True
    show.click()
    expect(page.get_by_role('alert').first).to_be_visible()
    expect(page.get_by_text('Проверено', exact=True)).to_have_count(0)
    assert len(notes) == 2
    browser.close()
    print('PASS published name search, hidden result, internal note, read-only and denied reload')
