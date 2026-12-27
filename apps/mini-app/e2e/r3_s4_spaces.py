"""Isolated local UI checks. No contacts with external services or real accounts."""
from pathlib import Path
from shutil import which
from subprocess import run
from tempfile import TemporaryDirectory
from playwright.sync_api import sync_playwright, expect

with TemporaryDirectory() as directory, sync_playwright() as pw:
    target = Path(directory) / 'check.js'
    run(['node_modules/.bin/esbuild', '--bundle', '--format=esm', '--loader=tsx',
         '--jsx=automatic', '--outfile=' + str(target)], check=True, input=b"""
import {createRoot} from 'react-dom/client';
import {MembershipCheck} from './src/screens/MembershipCheck';
import {CreateInternalSpace} from './src/components/CreateInternalSpace';
import {OwnRestrictions} from './src/screens/OwnRestrictions';
import {InitialSpacesPolicyPanel} from './src/components/InitialSpacesPolicyPanel';
import {S4DraftPreview} from './src/components/S4DraftPreview';
const space = {resource_id:'s',name:'Section',kind:'APP_SECTION',navigation_only:false,acl_scope:'APP_ACL'};
const snapshot = {tenant_id:'p',community_id:'c',subject_id:'self',checked_at:1,
 items:[{resource:'Section',until:null,join_blocked:true,messages_blocked:false,media_blocked:false}]};
createRoot(document.querySelector('main')).render(<>
 <S4DraftPreview ru parts={{heading:'h',intro:'i',question:'q',rules_body:'r'}}
  choices={['UNKNOWN','OTHER'].map(kind=>({key:kind,kind,ru:'x'.repeat(90),en:kind}))}/>
 <MembershipCheck project_id="p" submission_id="a" version={2} en/>
 <CreateInternalSpace project="p" community="c" ru={false} reload={async id=>id==='s'}/>
 <OwnRestrictions tenant="p" community="c" locale="en" subject="self" snapshot={snapshot}/>
 <OwnRestrictions tenant="p" community="c" locale="en" subject="another" snapshot={snapshot}/>
 <InitialSpacesPolicyPanel locale="en" communityId="c" policies={[]} activePolicy={null}
   spaces={[space,{...space,resource_id:'topic',kind:'FORUM_TOPIC',navigation_only:true}]}
   canPublish busy={false} review={null} onPublish={async ids=>document.title=ids.join(',')}/>
</>);
""")
    browser = pw.chromium.launch(executable_path=which('chromium'))
    page = browser.new_page(viewport={'width': 320, 'height': 740})
    page.set_default_timeout(3000)
    page.context.add_cookies([dict(name='genezis_csrf', value='fixture', url='https://local.invalid')])
    calls = []

    def serve(route):
        req = route.request
        if req.resource_type == 'document':
            return route.fulfill(content_type='text/html', body='<main></main><script type="module" src="/check.js"></script>')
        if req.url.endswith('/check.js'):
            return route.fulfill(path=target, content_type='text/javascript')
        if req.url.endswith('/FT.commands.v1'):
            assert req.post_data_json == dict(op='check_applicant_membership',
                                              project_id='p', submission_id='a', expected_version=2)
            calls.append('membership')
            result = dict(status='PRESENT')
            if calls.count('membership') == 2:
                result.update(checked_at=1)
            return route.fulfill(json=dict(result=result, correlation_id='test'))
        if not req.url.endswith('/FT.projects.v1'):
            return route.abort()
        body = req.post_data_json
        calls.append(body['op'])
        if body['op'] == 'list':
            result = dict(version=1, selected_project_id='p', projects=[dict(project_id='p', community_id='c',
                name='Project', state='ACTIVE', version=1, step='bot', resource_id=None, binding_id=None,
                project_session_linked=True, links_stale=False)])
        else:
            assert body['op'] == 'create_space' and body['project_id'] == 'p' and body['operation_id']
            assert body['name'] == 'Section'
            result = dict(resource_id='s', name='Section')
        route.fulfill(json=dict(result=result, correlation_id='test'))

    page.route('**/*', serve)
    page.goto('https://local.invalid/')
    test = page.get_by_test_id
    page.add_style_tag(path=target.with_suffix('.css'))
    trial = test('s4-trial')
    trial.locator('[type=radio]').last.check()
    trial.locator('textarea').fill('x')
    trial.locator('[type=checkbox]').check()
    expect(trial.get_by_role('status')).to_contain_text('заполнена')
    assert trial.evaluate('el=>el.scrollWidth <= el.clientWidth')
    trial.locator('[type=radio]').first.check()
    expect(trial.locator('textarea')).to_have_count(0)
    expect(trial.locator('form,button')).to_have_count(0)
    own = page.locator('details').filter(has_text='My restrictions')
    expect(own.first).to_contain_text('Joining')
    expect(own.last).not_to_contain_text('Section')
    expect(own.last).to_contain_text('Could not verify')
    expect(test('policy-space-toggle-topic')).to_be_disabled()
    test('policy-space-toggle-s').check()
    test('policy-publish-btn').click()
    expect(page).to_have_title('s')
    page.locator('input[name=name]').fill('Section')
    page.get_by_role('button', name='Create space').click()
    expect(page.get_by_text('Space added.')).to_be_visible()
    assert calls == ['list', 'create_space']
    check = page.get_by_role('button', name='Check membership')
    check.click()
    expect(page.get_by_text('In the group')).to_be_visible()
    check.click()
    expect(page.get_by_text('Could not verify membership')).to_be_visible()
    assert calls.count('membership') == 2
    browser.close()
    print('PASS trial isolation, own restrictions, policy selection, creation and readback')
