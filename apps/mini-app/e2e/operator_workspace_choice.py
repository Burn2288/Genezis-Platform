"""Run from apps/mini-app. Bundle the isolated Home control without editing Atlas."""
from shutil import which
from subprocess import run
from playwright.sync_api import expect, sync_playwright

bundle = run([
    'node_modules/.bin/esbuild', '--bundle', '--loader=tsx', '--jsx=automatic',
    '--define:process.env.NODE_ENV="production"',
], input="""
import {createRoot} from 'react-dom/client';
import {WorkspaceChoice} from './src/components/WorkspaceChoice';
const root = createRoot(document.querySelector('main'));
window.calls = [];
window.show = (mode) => {
  const context = {
    subject_id: mode === 'other' ? 'bob' : 'alice',
    global_owner: mode === 'owner',
    rights: mode === 'revoked' ? [] : ['registry.read'],
    spaces: mode === 'personal' ? [{kind:'personal'}] : [{kind:'personal'}, {kind:'platform'}],
  };
  const platform = {
    context: mode === 'loading' ? null : context,
    error: mode === 'error' ? 'unavailable' : '',
    allowed: !['personal','revoked','denied'].includes(mode),
    reload: () => window.calls.push('refresh'),
  };
  root.render(<><WorkspaceChoice locale={mode === 'admin' ? 'en' : 'ru'} subjectId="alice"
    platform={platform} onChoose={() => window.calls.push('choose')} />
    <output>{mode}</output></>);
};
""", capture_output=True, text=True, check=True).stdout

with sync_playwright() as pw:
    browser = pw.chromium.launch(executable_path=which('chromium'))
    page = browser.new_page(viewport=dict(width=320, height=640))
    page.set_default_timeout(3000)
    page.route('**/*', lambda route: route.abort())
    page.set_content('<div class="atlas"><main></main></div>')
    page.add_style_tag(path='src/styles/atlas.css')
    page.add_script_tag(content=bundle)
    choice = page.get_by_test_id('workspace-choice')
    for mode in ('owner', 'other', 'loading', 'error', 'admin', 'revoked', 'personal', 'denied'):
        page.evaluate('mode => window.show(mode)', mode)
        expect(page.locator('output')).to_have_text(mode)
        if mode in ('owner', 'admin'):
            expect(choice).to_have_accessible_name(
                'Сменить пространство' if mode == 'owner' else 'Switch workspace')
            assert page.evaluate('document.documentElement.scrollWidth <= innerWidth')
            choice.click()
        else:
            expect(choice).to_have_count(0)
    assert page.evaluate('window.calls') == ['refresh', 'choose'] * 2
    browser.close()
    print('PASS workspace choice, refresh order and account isolation at 320px')
