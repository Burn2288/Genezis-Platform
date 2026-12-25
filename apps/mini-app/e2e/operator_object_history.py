"""Audit history only. Run after npm run build. No external requests."""
from shutil import which
from urllib.parse import urlparse
from playwright.sync_api import expect, sync_playwright


queries = []


denied = False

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
    if path != '/v2/contracts/FT.platform.admin.v1':
        return route.fulfill(status=403, json={})
    body = route.request.post_data_json
    op = body['operation']
    if op == 'context':
        result = dict(subject_id='reader', global_owner=False, rights=['audit.read','registry.read'],
                      spaces=[dict(kind='personal'), dict(kind='platform')])
    elif op == 'list':
        result = dict(admins=[], owner_id='owner')
    elif op == 'audit':
        result = []
    elif op == 'resource_registry':
        assert body['resource_id'] == 'res1'
        result = dict(total=1, items=[dict(resource_id='res1', project_id='proj1',
                      name='Клуб', resource_type='GROUP', state='ACTIVE')])
    else:
        assert body['offset'] == 0
        queries.append(op)
        if denied:
            return route.fulfill(status=403, json={})
        result = [dict(at_secs=1700000000, **{
            'registrations': dict(id='subj-tg-123'),
            'project_creations': dict(id='proj1'),
            'appointments': dict(id='employee', action='grant', actor='owner', seq=2),
            'rights_changes': dict(id='employee', action='change', actor='owner', seq=3),
            'connections': dict(id='res1', project='proj1'),
        }[op])]
    return route.fulfill(json=dict(request_id=body['request_id'], result=result))


with sync_playwright() as pw:
    browser = pw.chromium.launch(executable_path=which('chromium'))
    page = browser.new_page(locale='ru-RU', viewport={'width': 320, 'height': 700})
    page.set_default_timeout(4000)
    page.route('**/*', serve)
    page.context.add_cookies([dict(name='genezis_csrf', value='fixture', url='https://local.invalid')])
    page.goto('https://local.invalid/app/')
    page.get_by_text('Платформа администратора').click()
    def click(label):
        page.get_by_role('button', name=label, exact=True).click()

    click('История')
    select = page.get_by_label('Раздел журнала')
    for source, label in [('registrations','Карточка пользователя'), ('project_creations','Открыть проект'),
                          ('appointments','Администратор назначен'), ('rights_changes','Права изменены'),
                          ('connections','Открыть ресурс')]:
        select.select_option(source)
        expect(page.get_by_text(label, exact=True)).to_be_visible()
        assert queries[-1] == source
    click('Открыть ресурс')
    dialog = page.get_by_role('dialog')
    expect(dialog.get_by_text('Клуб', exact=True)).to_be_visible()
    page.keyboard.press('Escape')
    denied = True
    page.locator('section').filter(has=page.get_by_text('Открыть ресурс', exact=True)).last.get_by_text('Обновить', exact=True).click()
    expect(page.get_by_role('alert').first).to_be_visible()
    expect(page.get_by_text('proj1 / res1')).to_have_count(0)
    browser.close()
    print('PASS five sources, scoped resource card, denied refresh')
