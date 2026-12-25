"""User card test plan. Run after npm run build. No external requests."""
from shutil import which
from urllib.parse import urlparse
from playwright.sync_api import expect, sync_playwright


staff = dict(subject_id='subj-tg-123', status='active', version=3, rights=['registry.read'])
calls = []
rights = ['portal.plan.read']
project = dict(project_id='proj-alpha', community_id='comm-alpha', name='Club', state='ACTIVE',
               presentation_role='MEMBER', version=1, default_locale='ru')
limits = dict(max_rules=10, max_resources=5, max_exports_per_day=5, retention_days=90,
              custom_spaces_enabled=True)


def serve(route):
    url = urlparse(route.request.url)
    if url.netloc != 'local.invalid':
        return route.abort()
    path = url.path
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
            subject_id='owner', session_id='session', role='owner',
            purpose='STANDARD', version=1, capability_version=1)))
    if 'home.context' in path:
        return route.fulfill(json=dict(request_id='home', result=dict(subject_id='owner',
            active_project_id='proj-alpha', active_community_id='comm-alpha', projects=[project])))
    if 'home.read' in path:
        return route.fulfill(json=dict(request_id='read', result=dict(community_id='comm-alpha',
            name='Club', grant=dict(state='NONE'), actions=[], permitted_actions=[])))
    if 'portal.projection' in path:
        assert route.request.post_data_json['scope'] == dict(kind='TENANT', tenant_id='proj-alpha')
        calls.append('projection')
        plan = dict(tenant_id='proj-alpha', plan_id='pol-alpha-plan', plan_tier='FREE', version=1,
                    billing_payments_enabled=False, entitlement_grants_admin_rights=False,
                    rules_used=0, resources_used=0, exports_used=0, last_change_reason=None, limits=limits)
        return route.fulfill(json=dict(request_id='portal', result=dict(subject_id='owner',
            tenant_id='proj-alpha', permitted_actions=rights, entitlements=plan)))
    if 'plan.change' in path or 'assurance' in path:
        calls.append('unexpected write')
    if path != '/v2/contracts/FT.platform.admin.v1':
        return route.fulfill(status=403, json={})
    body = route.request.post_data_json
    op = body['operation']
    calls.append(op)
    if op == 'context':
        result = dict(subject_id='owner', global_owner=True,
                      rights=['registry.read', 'registry.manage', 'audit.read'],
                      spaces=[dict(kind='personal'), dict(kind='platform')])
    elif op == 'list':
        result = dict(owner_id='owner', admins=[staff])
    elif op == 'users':
        row = dict(subject_id=staff['subject_id'], admin_status=None, version=0, global_owner=False)
        if 'plans_offset' in body:
            assert body['q'] == '123' and body['limit'] == 1
            items = [dict(project_id=key, name='proj-alpha', tier='FREE', default_plan=False,
                          rules=[0, 10], resources=[0, 5], exports=[0, 5])
                     for key in ['prod', 'proj-beta', 'proj-alpha']]
            row['plans'] = dict(items=items, offset=0, next_offset=None)
        result = dict(items=[row], total=1, limit=body['limit'], offset=0, next_offset=None)
    else:
        return route.fulfill(status=403, json={})
    return route.fulfill(json=dict(request_id=body['request_id'], result=result))


with sync_playwright() as pw:
    browser = pw.chromium.launch(executable_path=which('chromium'))
    page = browser.new_page(locale='ru-RU', viewport={'width': 320, 'height': 700})
    page.set_default_timeout(4000)
    page.route('**/*', serve)
    page.context.add_cookies([dict(name='genezis_csrf', value='fixture', url='https://local.invalid')])
    page.goto('https://local.invalid/app/')
    page.get_by_text('Платформа владельца').click()
    def click(label):
        page.get_by_role('button', name=label, exact=True).click()

    click('Пользователи платформы')
    page.locator('button.at-link').filter(has_text=staff['subject_id']).click()
    with page.expect_response('**/CR-19.portal.projection.v1'):
        click('Тарифы и лимиты')
    button = page.get_by_test_id('user-card-test-plan')
    expect(button).to_have_count(0)
    rights.append('portal.plan.manage')
    click('Тарифы и лимиты')
    expect(button).to_have_count(1)
    click('Тестовый тариф проекта')
    expect(page.get_by_test_id('test-plan-management')).to_be_visible()
    assert calls.count('projection') == 3 and 'unexpected write' not in calls
    print('PASS user card, selected project, server permissions, no writes')
