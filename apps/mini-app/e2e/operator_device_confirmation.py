"""Local Chromium, real browser key storage and signing, intercepted FT responses."""
from shutil import which
from urllib.parse import urlparse
from playwright.sync_api import expect, sync_playwright

base = 'https://local.invalid/app/'
tenant, community, form = 'ft-project-78', 'fixture-community', 'fixture-form'
calls, errors, keys, requests = [], [], [], []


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

    def ok(**result):
        return route.fulfill(json=dict(request_id='test', result=result, correlation_id='fixture'))

    if 'session.read' in path:
        return ok(subject_id='actor', session_id='session', role='member', purpose='STANDARD',
                  version=1, capability_version=1)
    if 'preferences.read' in path:
        return route.fulfill(status=403, json={})
    if 'FT.platform.admin' in path:
        return ok(subject_id='actor', global_owner=False, rights=[], spaces=[dict(kind='personal')])
    if 'home.context' in path:
        project = dict(project_id=tenant, name='Клуб', state='ACTIVE', version=1,
                       community_id=community, presentation_role='OWNER', default_locale='ru')
        return ok(subject_id='actor', projects=[project], active_project_id=tenant,
                  active_community_id=community)
    if 'home.read' in path:
        return ok(community_id=community, name='Клуб', description='', publication_state='UNCONFIGURED',
                  grant=dict(state='NONE'), actions=[], observation='UNKNOWN',
                  permitted_actions=[dict(command_id='CR-04.form.versions.list.v1', resource_id=None)])
    if 'onboarding.projection' in path:
        return ok(view='EDITOR', editor=dict(community_id=community, community_version=1,
                  active_form_id=form, active_draft_version=4, current_published_version=None,
                  current_rules_version=None, capabilities=dict(can_draft=True, can_preview=True,
                  can_list_versions=True, can_publish=True)))
    if 'form.versions.list' in path:
        return ok(form_id=form, next_after_version=None,
                  versions=[dict(version=4, state='DRAFT', published_at=None)])
    if 'form.preview' in path:
        return ok(form_id=form, version=4, locale='ru', locale_fallback=False,
                  choices=[dict(choice_id='choice', label='Друзья', kind='KNOWN')],
                  rules_text='Правила', rules_i18n=dict(ru='Правила', en='Rules'))
    if 'FT.connection' in path:
        q = route.request.post_data_json
        assert q['command_id'] == 'CR-04.form.publish.v1'
        request = q['request']
        assert request['expected_version'] == 4 and request['input']['form_id'] == form
        assert request['input']['community_id'] == community and request['scope']['tenant_id'] == tenant
        calls.append(q['op'])
        keys.append(q['public_key'])
        if q['op'] == 'confirm':
            requests.append(request)
            return ok(challenge_id=f'challenge-{len(requests)}', enrolling=len(requests) == 1,
                      expires_at=4070908800)
        assert q['op'] == 'prove' and request == requests[-1]
        assert q['challenge_id'] == f'challenge-{len(requests)}' and len(q['signature']) == 128
        return ok(proof_id='fixture-proof', expires_at=4070908800)
    errors.append(path)
    route.fulfill(status=403, json={})


with sync_playwright() as pw:
    browser = pw.chromium.launch(executable_path=which('chromium'))
    page = browser.new_page(locale='ru-RU', viewport=dict(width=384, height=590))
    page.context.add_cookies([dict(name='genezis_csrf', value='fixture', url=base)])
    page.set_default_timeout(4500)
    page.on('pageerror', lambda e: errors.append(str(e)))
    page.route('**/*', serve)
    page.goto(base + 'forms')
    panel = page.get_by_test_id('form-publish-stepup-panel')
    publish = page.get_by_test_id('form-publish-confirm-btn')
    page.get_by_role('button', name='Версии и публикация', exact=True).click()
    for first in (True, False):
        expect(panel).to_contain_text('Публикация анкеты · Клуб · Черновик №4')
        expect(publish).to_be_disabled()
        page.get_by_test_id('form-publish-stepup-start-btn').click()
        if first:
            expect(panel).to_contain_text('только на своём устройстве')
            assert calls == ['confirm']
            panel.get_by_text('Привязать устройство и подтвердить').click()
        expect(panel).to_contain_text('Анкета ещё не опубликована')
        expect(publish).to_be_enabled()
        assert 'fixture-proof' not in panel.inner_text()
        assert page.evaluate('document.documentElement.scrollWidth <= innerWidth')
        panel.get_by_text('Отменить подтверждение').click()
    expect(publish).to_be_disabled()
    assert len(set(keys)) == 1 and calls == ['confirm', 'prove'] * 2 and not errors, (calls, errors)
    browser.close()
    print('PASS enrollment, existing browser, explicit action and cancellation')
