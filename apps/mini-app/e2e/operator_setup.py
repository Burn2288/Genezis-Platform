"""Run from apps/mini-app after npm run build. Local Chromium, intercepted API only."""
from shutil import which
from urllib.parse import urlparse

from playwright.sync_api import expect, sync_playwright

BASE = 'https://local.invalid/app/'

with sync_playwright() as pw:
    browser = pw.chromium.launch(executable_path=which('chromium'))
    page = browser.new_page(locale='ru-RU', viewport=dict(width=320, height=740))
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

        if 'session.read' in path:
            return ok(dict(subject_id=actor, session_id='session-' + actor, role='member',
                           purpose='STANDARD', version=1, capability_version=1))
        if 'FT.platform.admin' in path:
            return ok(dict(subject_id=actor, global_owner=False, rights=[], spaces=[dict(kind='personal')]))
        if 'preferences.read' in path:
            return route.fulfill(status=403, json={})
        if 'FT.projects' in path:
            return ok(dict(version=0, selected_project_id=None, projects=[]))
        q = route.request.post_data_json
        if 'home.context' in path:
            active = q['scope'].get('tenant_id', first)
            return ok(dict(subject_id=actor, projects=list(projects.values()),
                           active_project_id=active, active_community_id=projects[active]['community_id']))
        tenant = q['scope']['tenant_id']
        assert tenant in (first, second), q
        project = projects[tenant]
        community = project['community_id']
        if 'home.read' in path:
            assert q['input']['community_id'] == community
            return ok(dict(community_id=community, name='Читатели', description='', publication_state='PUBLISHED',
                           actions=[], grant=dict(state='NONE'), observation='UNKNOWN', permitted_actions=[]))
        if 'project.read' in path:
            calls.append(tenant)
            if mode == 'denied':
                return route.fulfill(status=403, json={})
            if mode == 'wrong':
                return ok(dict(project, project_id='wrong', name='Чужой проект'))
            group = dict(community_id=community, community_version=3, primary_resource_id='resource-' + tenant,
                         resource_version=5, state='VERIFIED', kind='GROUP') if tenant == first else None
            return ok(dict(project, resource_setup=group))
        if 'resource.read' in path or 'binding.list' in path:
            return ok(dict(items=[]))
        if 'custody.status' in path:
            return ok(dict(receipts=[]))
        errors.append(path)
        route.fulfill(status=403, json={})

    actor = 'owner'
    first, second = 'primary-' + 'a' * 64, 'other-' + 'b' * 64
    projects = {key: dict(project_id=key, community_id='community-' + key, version=2,
                          name=name, state=state, presentation_role=role, default_locale='ru')
                for key, name, state, role in [(first, 'Книжный клуб', 'ACTIVE', 'OWNER'),
                                               (second, 'Фотостудия', 'STAGED', 'ADMIN'),
                                               ('member', 'Театр', 'ACTIVE', 'MEMBER')]}
    page.route('**/*', serve)
    main = page.locator('main')

    def fits():
        assert page.evaluate('document.documentElement.scrollWidth <= innerWidth')

    def check_button(button):
        assert button.bounding_box()['height'] >= 48
        contrast = button.evaluate(r"""el => {
          const style = getComputedStyle(el);
          function lum(color) {
            const rgb = color.match(/\d+/g).slice(0, 3).map(n => n / 255)
              .map(x => x <= 0.04045 ? x / 12.92 : ((x + 0.055) / 1.055) ** 2.4);
            return rgb[0]*0.2126 + rgb[1]*0.7152 + rgb[2]*0.0722;
          }
          const a = lum(style.color), b = lum(style.backgroundColor);
          return (Math.max(a,b)+0.05)/(Math.min(a,b)+0.05);
        }""")
        assert contrast >= 4.5, (button.inner_text(), contrast)

    for width, height in ((384, 590), (320, 740), (1280, 800)):
        mode = 'ready'
        page.set_viewport_size(dict(width=width, height=height))
        page.goto(BASE + 'setup')
        expect(main.locator('h1')).to_have_text('Настройки проекта')
        expect(main).to_contain_text('Права подтверждены')
        card = page.get_by_test_id('project-detail-card')
        expect(card).to_contain_text('Книжный клуб')
        expect(card).to_contain_text('Активен')
        switch = page.get_by_test_id('project-item-' + second)
        for theme in ('dark', 'light'):
            page.emulate_media(color_scheme=theme)
            fits()
            assert all(x not in main.inner_text() for x in
                       ('BYOB', 'Bootstrap', 'CR-01', 'Создать проект', first, second, 'Театр'))
            for button in [switch, *main.get_by_role('tab').all(),
                           page.get_by_test_id('setup-refresh-btn'), page.get_by_test_id('setup-back-home-btn')]:
                check_button(button)
        main.locator('summary').click()
        assert first in main.inner_text()
        fits()
        for tab in ('resources', 'custody', 'binding', 'lifecycle'):
            page.get_by_test_id('setup-tab-' + tab).click()
            assert 'BYOB' not in main.inner_text()
            main.locator('summary').first.click()
            expect(page.get_by_test_id(tab + '-panel')).to_be_visible()
            fits()
        page.get_by_test_id('setup-tab-projects').click()
        switch.click()
        expect(card).to_contain_text('Фотостудия')
        expect(card).to_contain_text('Ожидает активации')
        expect(main).to_contain_text('Пока не настроена')
        assert calls[-1] == second
        fits()
    mode = 'wrong'
    page.goto(BASE + 'setup')
    expect(main.get_by_role('alert')).to_contain_text('Не удалось подтвердить')
    assert 'Чужой проект' not in main.inner_text()
    mode = 'denied'
    main.get_by_text('Повторить загрузку').click()
    expect(main.get_by_role('alert')).to_contain_text('Нет доступа')
    mode = 'ready'
    main.get_by_text('Повторить загрузку').click()
    expect(main).to_contain_text('Права подтверждены')
    assert not errors, errors
    print('PASS operator setup 384x590, 320, desktop, contrast, tabs, selection, mismatched scope and retry')
