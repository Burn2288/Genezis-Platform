"""Run from apps/mini-app after npm run build. Local Chromium, intercepted API only."""
from r4_root import browser_path, viewport, capture
from urllib.parse import urlparse

from playwright.sync_api import expect, sync_playwright

BASE = 'https://local.invalid/app/'
import sys
workspace = '--workspace' in sys.argv
TENANT = 'ft-project-78' if workspace else 'personal-78'
COMMUNITY = 'book-club-23'
SCOPE = dict(kind='TENANT', tenant_id=TENANT)

with sync_playwright() as pw:
    browser = pw.chromium.launch(executable_path=browser_path)
    page = browser.new_page(locale='ru-RU', viewport=viewport)
    page.context.add_cookies([dict(name='genezis_csrf', value='fixture', url=BASE)])
    page.set_default_timeout(5000)
    errors, calls = [], []
    page.on('pageerror', lambda error: errors.append(str(error)))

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

        if 'FT.session.idle' in path:
            return ok(dict(session_id='session-' + actor, minutes=10, max_minutes=60, remaining_ms=599000))
        if 'session.read' in path:
            return ok(dict(subject_id=actor, session_id='session-' + actor, role='admin',
                           purpose='STANDARD', version=1, capability_version=1))
        if 'FT.platform.admin' in path:
            return ok(dict(subject_id=actor, global_owner=False, rights=[], spaces=[dict(kind='personal')]))
        if 'preferences.read' in path:
            return route.fulfill(status=403, json={})
        if 'FT.projects' in path:
            return ok(dict(version=0, selected_project_id=None, projects=[]))
        q = route.request.post_data_json
        if 'home.context' in path:
            project = dict(project_id=TENANT, name='Книжный клуб', version=2, state='ACTIVE',
                           community_id=COMMUNITY, presentation_role='OWNER' if workspace else 'ADMIN', default_locale='ru')
            return ok(dict(subject_id=actor, projects=[project], diagnostics_permitted=False,
                           active_project_id=TENANT, active_community_id=COMMUNITY))
        if 'home.read' in path:
            return ok(dict(community_id=COMMUNITY, name='Читатели', description='',
                           publication_state='PUBLISHED', actions=[], onboarding=dict(state='SUBMITTED'),
                           grant=dict(state='NONE'), observation='UNKNOWN',
                           permitted_actions=[dict(command_id=c, resource_id=None)
                                              for c in (['source.aggregate.read','access.read','moderation.read','rule.read'] if workspace else ['source.aggregate.read'])]))
        if 'resource.read' in path:
            return ok(dict(items=[dict(resource_id='r',community_id=COMMUNITY,resource_type='GROUP',state='ACTIVE',is_administrator=True)]))
        if 'binding.list' in path:
            return ok(dict(items=[dict(binding_id='b',primary_resource_id='r',project_id=TENANT,binding_state='ACTIVE',bot_id='123')]))
        if 'FT.commands' in path:
            return ok(dict(project_id=TENANT,binding_id='b',resource_id='r',history=[],operations=[],commands=[],catalog=dict(items=[dict(name='help',version=1,enabled=True,custom=False,last=None,rules=None)],reports=[])))
        assert path.endswith('CR-04.onboarding.projection.v1'), path
        assert q['scope'] == dict(SCOPE, resource_id=COMMUNITY), q
        data = q['input']
        assert data['view'] == 'ANALYTICS' and data['community_id'] == COMMUNITY
        assert data['as_of'] == data['to']
        from datetime import datetime
        days = (datetime.fromisoformat(data['to']) - datetime.fromisoformat(data['from'])).days
        calls.append(days)
        group = dict(choice_label='От друзей' if days == 7 else 'hidden-source',
                     campaign_id="promo", campaign_revision=1, form_version=2, completed_count=6, suppressed=False)
        return ok(dict(view='ANALYTICS', analytics=dict(
            tenant_id=TENANT, community_id=COMMUNITY, coverage_start=data['from'],
            coverage_end=data['to'], as_of=data['as_of'], coverage_complete=True,
            eligible_count=12, answered_count=9, unknown_count=3, suppressed=days == 1,
            campaign_touches=dict(suppressed=False, rows=[
                dict(kind="FIRST", campaign_id="promo", revision=1, people=5),
                dict(kind="REENTRY", campaign_id="promo", revision=1, people=3),
            ]),
            admissions=dict(new_members=5, submitted=9, approved=6, declined=3),
            source_groups=[group], suppressed_groups_count=0, next_cursor=None)))

    actor = 'admin'
    page.route('**/*', serve)
    if workspace:
        page.goto(BASE + 'workspace')
        grid=page.locator('.r85-grid')
        expect(grid.get_by_text('Включено · 1 / 1')).to_be_visible()
        assert grid.locator('button').nth(6).bounding_box()['width']>260
        page.locator('html').evaluate('(el)=>el.dataset.r85View="compact"')
        expect(grid.get_by_text('Включено · 1 / 1')).not_to_be_visible()
        assert grid.locator('button').nth(6).bounding_box()['width']<180
        grid.get_by_text('Аналитика',exact=True).click()
        expect(page).to_have_url(BASE+'analytics')
    else:
        page.goto(BASE + 'analytics')
    for value in ['Новые участники · 5', '75%', '6', '3', 'Неизвестный источник · 3',
                  '6 из 9 · 66,67%']:
        expect(page.get_by_text(value, exact=True)).to_be_visible()
    expect(page.get_by_text('От друзей', exact=True)).to_be_visible()
    expect(page.get_by_role("heading",name="Аналитика проекта")).to_be_visible()
    expect(page.get_by_text("Книжный клуб",exact=True).first).to_be_visible()
    for label in ("Заполненные анкеты","Отправлено заявок"):
        expect(page.get_by_text(label,exact=True).locator("..").locator("dd")).to_have_text("9")
    capture(page, "153")
    touches = page.get_by_test_id("campaign-touches")
    for title, people in [("Первичное касание", 5), ("Повторный вход", 3)]:
        section = touches.locator("section").filter(has_text=title)
        expect(section.locator("li")).to_have_text(f"promo · Версия 1 — {people}")
    page.get_by_role('combobox', name='Период').select_option('cohort_24h')
    expect(page.get_by_text('Статистика скрыта', exact=False)).to_be_visible()
    expect(touches).to_have_count(0)
    assert 'hidden-source' not in page.content() and '75%' not in page.content()
    assert calls == [7, 1] and not errors, (calls, errors)
    browser.close()
    print('PASS scoped application analytics, period change and suppression')
