"""Run from apps/mini-app. Isolated screen with local CR-06 fixtures."""
from shutil import which
from subprocess import check_output

from playwright.sync_api import expect, sync_playwright

bundle = check_output([
    'node_modules/.bin/esbuild', '--bundle', '--loader=tsx', '--jsx=automatic',
    '--format=esm', '--define:process.env.NODE_ENV="production"',
], input=b"""
import { createRoot } from 'react-dom/client';
import { ParticipantsView } from './src/screens/ParticipantsView';
createRoot(document.querySelector('main')).render(
  <ParticipantsView tenantId="ft-project-a" communityId="club" sessionKey="test" locale="ru" />
);
""")

base = 'https://local.invalid/'
tenant = 'ft-project-a'
mode = 'ok'
reads = []
row = dict(tenant_id=tenant, community_id='club', subject_id='subj-tg-123',
           applicant_label='Applicant (private)', created_at='2026-01-01T00:00:00Z',
           resource_id='private-space', telegram_observation='PRESENT',
           source_summary='Source: private-answer', history=[dict(action='AUTO_ENQUEUE', from_state=None)],
           kind='JOIN', state='DECLINED', onboarding_state=None)
rows = [row, dict(row, subject_id='private-id'),
        dict(row, subject_id='subj-tg-999', community_id='other'),
        dict(row, state='APPROVED', resource_id='private-other', telegram_observation='UNKNOWN',
             history=[dict(action='MANUAL_REQUEST', from_state=None)], operation=dict(state='CONFIRMED'), created_at='2026-02-01T00:00:00Z', onboarding_state='SUBMITTED')]


def serve(route):
    req = route.request
    if req.url == base:
        return route.fulfill(content_type='text/html', body='<main></main><script type="module" src="/app.js"></script>')
    if req.url == base + 'app.js':
        return route.fulfill(content_type='text/javascript', body=bundle)
    if req.url.startswith(base + 'v2/contracts/') and not req.url.endswith('CR-06.access.projection.v1'):
        q = req.post_data_json
        assert q['scope']['tenant_id'] == tenant
        data = q['input']
        reads.append(req.url)
        if req.url.endswith('CR-03.spaces.projection.v1'):
            assert data == dict(community_id='club', subject_id='subj-tg-123')
            result = dict(tenant_id=tenant, community_id='club', target_subject_id='subj-tg-123',
                          selected_interests=['Книги'], available_interest_tags=['private'],
                          spaces=[dict(tenant_id=tenant, community_id='club', resource_id='reading',
                                       name='Читальный зал', effective_grant_id='g1', effective_grant_state='GRANTED',
                                       observation_state='ABSENT', navigation_only=False),
                                  dict(tenant_id=tenant, community_id='club', resource_id='old',
                                       name='private', effective_grant_state='REVOKED', observation_state='PRESENT')],
                          grants=[dict(tenant_id=tenant, community_id='club', resource_id='reading',
                                       subject_id='subj-tg-123', grant_id='g1', state='GRANTED')])
            if mode == 'mismatch':
                result.update(target_subject_id='other', selected_interests=['private'])
        elif req.url.endswith('CR-08.moderation.effective.read.v1'):
            assert data['subject_id'] == 'subj-tg-123' and data['resource_id'] == q['scope']['resource_id']
            if data['resource_id'] == 'private-space':
                return route.fulfill(status=403, json=dict(code='FORBIDDEN'))
            result = dict(data, effective_state='RESTRICTED', explanation='private')
        elif req.url.endswith('CR-11.ticket.list.v1'):
            assert data == dict(view='QUEUE', community_id='club')
            ticket = dict(tenant_id=tenant, community_id='club', author_subject_id='subj-tg-123',
                          state='OPEN', kind='GENERAL', created_at=row['created_at'], body='private')
            result = dict(data, tenant_id=tenant, tickets=[ticket, dict(ticket, author_subject_id='other',
                          kind='APPEAL'), dict(ticket, community_id='other', kind='APPEAL')])
        else:
            raise AssertionError(req.url)
        return route.fulfill(json=dict(request_id=q['request_id'], result=result))
    if req.url != base + 'v2/contracts/CR-06.access.projection.v1':
        return route.abort()
    q = req.post_data_json
    assert q['scope'] == dict(kind='TENANT', tenant_id=tenant)
    assert q['input'] == dict(view='QUEUE', state_filter='ALL')
    if mode == 'denied':
        return route.fulfill(status=403, json=dict(code='FORBIDDEN'))
    data = dict(tenant_id=tenant, resource_id=None, view='QUEUE', state_filter='ALL',
                items=rows if mode == 'ok' else [dict(row, tenant_id='foreign')])
    route.fulfill(json=dict(request_id=q['request_id'], result=data))


with sync_playwright() as pw:
    browser = pw.chromium.launch(executable_path=which('chromium'))
    page = browser.new_page(viewport=dict(width=320, height=640))
    page.route('**/*', serve)
    page.goto(base)
    main = page.locator('main')
    expect(main.locator('details')).to_have_count(2)
    expect(main).to_contain_text('Нет данных об оформлении')
    for term in ['private', '999', 'subj-', 'APPROVED']:
        expect(main).not_to_contain_text(term)
    field = main.get_by_role('searchbox')
    field.fill('999')
    expect(main).to_contain_text('Ничего не найдено')
    for term in ['отправлена', '123']:
        field.fill(term)
        expect(main.locator('details')).to_have_count(1)
    assert not reads
    main.locator('summary').click()
    expect(main).to_contain_text('Книги')
    expect(main).to_contain_text('Читальный зал')
    expect(main).to_contain_text('Ресурс № 1 · Есть ограничения')
    expect(main).to_contain_text('Ресурс № 2 · Данные недоступны')
    expect(main).to_contain_text('Обращение · Открыто')
    expect(main).not_to_contain_text('Апелляция')
    expect(main).to_contain_text('Вступление · Одобрена')
    expect(main).to_contain_text('Всего заявок · 2')
    entries = main.locator('details[open] li')
    expect(entries).to_have_count(2)
    expect(entries.first).to_contain_text('Источник · Ручная заявка')
    expect(entries.first).to_contain_text('Ресурс № 1')
    expect(entries.last).to_contain_text('Источник · Из анкеты')
    expect(entries.last).to_contain_text('Отклонена')
    expect(main).to_contain_text('Ресурс № 1 · Нет подтверждения')
    expect(main).to_contain_text('Ресурс № 2 · Присутствие подтверждено')
    expect(main).not_to_contain_text('private')
    assert page.evaluate('document.documentElement.scrollWidth <= innerWidth')
    mode = 'mismatch'
    main.locator('summary').click()
    expect(main.get_by_text('Книги')).to_have_count(0)
    main.locator('summary').click()
    expect(main.get_by_text('Данные недоступны', exact=True)).to_be_visible()
    expect(main).not_to_contain_text('Читальный зал')
    expect(main).not_to_contain_text('private')
    for mode, message in [('foreign', 'Не удалось загрузить список'), ('denied', 'Нет доступа к списку')]:
        main.get_by_role('button', name='Обновить').click()
        expect(main.get_by_role('alert')).to_have_text(message)
        expect(main.locator('details')).to_have_count(0)
    browser.close()
    print('OPERATOR_PARTICIPANTS_OK')
