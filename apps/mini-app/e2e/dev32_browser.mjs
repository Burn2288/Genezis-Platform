#!/usr/bin/env node
/**
 * DEV-32 Combined Functional Existing-Member Entry Migration Browser E2E (`dev32_browser.mjs`).
 *
 * Pure Node 22.14.0 ESM (zero npm dependencies).
 * Exercises all 10 DEV-32 scenarios (`C01`–`C10`) and `FC-ENTRY-MIGRATION` against real
 * `--release genezis-core` + isolated TLS PostgreSQL across a real `SIGTERM` Core restart
 * onto a fresh loopback port, capturing 10 distinct validated clean PNG screenshots.
 */

import crypto from 'node:crypto';
import fs from 'node:fs';
import net from 'node:net';
import path from 'node:path';
import process from 'node:process';
import { spawn } from 'node:child_process';

const PNG_MAGIC = Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]);
const REQUIRED_SCREENSHOTS = [
  '01_migration_workspace.png',
  '02_migration_plan_commit.png',
  '03_migration_running_notice.png',
  '04_migration_pause_resume.png',
  '05_enforcement_authorized.png',
  '06_migration_finished_unknown_ops.png',
  '07_post_restart_resume.png',
  '08_mobile_320px.png',
  '09_desktop_migration.png',
  '10_english_migration.png',
];

const VERIFIED_SUBJECTS = [
  'subj-dev25-member',
  'subj-dev32-mig-1',
  'subj-dev32-mig-2',
  'subj-dev32-mig-3',
];

let currentStepTag = 'C01_INIT';
function setStep(tag) {
  currentStepTag = tag;
}

function assert(cond, msg) {
  if (!cond) {
    throw new Error(`ASSERTION_FAILED: ${currentStepTag}: ${msg}`);
  }
}

function sleep(ms) {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

function randId(prefix) {
  return `${prefix}-${crypto.randomBytes(6).toString('hex')}`;
}

function parseArgs(argv) {
  const out = {
    phase: 1,
    baseUrl: '',
    adapterSecretFile: '',
    screenshotDir: '',
    stateFile: '',
    chromeBin: '',
  };
  for (let i = 2; i < argv.length; i += 1) {
    const a = argv[i];
    const next = argv[i + 1];
    if (a === '--phase' && next) {
      out.phase = Number(next);
      i += 1;
    } else if (a.startsWith('--phase=')) {
      out.phase = Number(a.slice('--phase='.length));
    } else if (a === '--base-url' && next) {
      out.baseUrl = next.replace(/\/+$/, '');
      i += 1;
    } else if (a === '--adapter-secret-file' && next) {
      out.adapterSecretFile = next;
      i += 1;
    } else if (a === '--screenshot-dir' && next) {
      out.screenshotDir = next;
      i += 1;
    } else if (a === '--state-file' && next) {
      out.stateFile = next;
      i += 1;
    } else if (a === '--chrome-bin' && next) {
      out.chromeBin = next;
      i += 1;
    }
  }
  assert(out.phase === 1 || out.phase === 2, `invalid --phase ${out.phase}`);
  assert(out.baseUrl.startsWith('http://127.0.0.1:'), `invalid --base-url ${out.baseUrl}`);
  assert(out.adapterSecretFile.length > 0, 'missing --adapter-secret-file');
  assert(out.screenshotDir.length > 0, 'missing --screenshot-dir');
  assert(out.stateFile.length > 0, 'missing --state-file');
  return out;
}

function readAdapterToken(filePath) {
  const parsed = JSON.parse(fs.readFileSync(filePath, 'utf8'));
  assert(typeof parsed.token === 'string' && parsed.token.length >= 8, 'invalid adapter secret file');
  return parsed.token;
}

function findChromeBinary(explicit) {
  if (explicit && fs.existsSync(explicit)) {
    return explicit;
  }
  const candidates = [
    process.env.DEV32_CHROME_BIN,
    process.env.DEV31_CHROME_BIN,
    process.env.DEV30_CHROME_BIN,
    '/usr/bin/google-chrome',
    '/usr/bin/google-chrome-stable',
    '/usr/bin/chromium',
    '/usr/bin/chromium-browser',
    '/snap/bin/chromium',
  ].filter(Boolean);
  for (const c of candidates) {
    if (fs.existsSync(c)) {
      return c;
    }
  }
  throw new Error('chromium binary not found');
}

function allocateLoopbackPort() {
  return new Promise((resolve, reject) => {
    const srv = net.createServer();
    srv.unref();
    srv.on('error', reject);
    srv.listen(0, '127.0.0.1', () => {
      const addr = srv.address();
      const port = typeof addr === 'object' && addr ? addr.port : 0;
      srv.close(() => resolve(port));
    });
  });
}

async function httpJson(url, opts = {}) {
  const res = await fetch(url, opts);
  const text = await res.text();
  let json = null;
  try {
    json = JSON.parse(text);
  } catch {
    json = null;
  }
  return { status: res.status, headers: res.headers, text, json };
}

function parsePngDims(buf, name) {
  assert(buf.length > 64, `${name}: png too small (${buf.length} bytes)`);
  assert(buf.subarray(0, 8).equals(PNG_MAGIC), `${name}: invalid PNG magic`);
  assert(buf.subarray(12, 16).toString('ascii') === 'IHDR', `${name}: missing IHDR`);
  return { width: buf.readUInt32BE(16), height: buf.readUInt32BE(20) };
}

// ============================================================================
// Pure Node 22 WebSocket CDP Client
// ============================================================================

class CdpBrowser {
  constructor(chromePath, debugPort, userDataDir) {
    this.chromePath = chromePath;
    this.debugPort = debugPort;
    this.userDataDir = userDataDir;
    this.proc = null;
    this.ws = null;
    this.nextId = 1;
    this.pending = new Map();
    this.listeners = new Map();
    this.browserVersion = 'unknown';
  }

  async launch() {
    const args = [
      '--headless=new',
      '--no-sandbox',
      '--disable-setuid-sandbox',
      '--disable-dev-shm-usage',
      '--disable-gpu',
      '--disable-extensions',
      '--disable-background-networking',
      '--disable-sync',
      '--no-first-run',
      '--no-default-browser-check',
      '--mute-audio',
      '--window-size=390,844',
      `--user-data-dir=${this.userDataDir}`,
      '--remote-debugging-address=127.0.0.1',
      `--remote-debugging-port=${this.debugPort}`,
      'about:blank',
    ];
    this.proc = spawn(this.chromePath, args, { stdio: ['ignore', 'pipe', 'pipe'] });
    this.proc.stderr.on('data', () => {});
    this.proc.stdout.on('data', () => {});

    const deadline = Date.now() + 20_000;
    let wsUrl = '';
    while (Date.now() < deadline) {
      if (this.proc.exitCode !== null) {
        throw new Error(`chromium exited early with code ${this.proc.exitCode}`);
      }
      try {
        const v = await httpJson(`http://127.0.0.1:${this.debugPort}/json/version`);
        if (v.status === 200 && v.json?.webSocketDebuggerUrl) {
          wsUrl = v.json.webSocketDebuggerUrl;
          this.browserVersion = v.json.Browser || 'chromium';
          break;
        }
      } catch {
        // retry
      }
      await sleep(100);
    }
    assert(wsUrl.length > 0, 'timed out waiting for Chromium CDP /json/version');

    this.ws = new WebSocket(wsUrl);
    await new Promise((resolve, reject) => {
      const timer = setTimeout(() => reject(new Error('CDP WebSocket connect timeout')), 10_000);
      this.ws.addEventListener('open', () => {
        clearTimeout(timer);
        resolve();
      });
      this.ws.addEventListener('error', (ev) => {
        clearTimeout(timer);
        reject(new Error(`CDP WebSocket error: ${ev?.message || 'unknown'}`));
      });
    });

    this.ws.addEventListener('message', (ev) => {
      const raw = typeof ev.data === 'string' ? ev.data : Buffer.from(ev.data).toString('utf8');
      let msg;
      try {
        msg = JSON.parse(raw);
      } catch {
        return;
      }
      if (typeof msg.id === 'number') {
        const entry = this.pending.get(msg.id);
        if (entry) {
          this.pending.delete(msg.id);
          if (msg.error) {
            entry.reject(new Error(`CDP ${entry.method}: ${msg.error.message || JSON.stringify(msg.error)}`));
          } else {
            entry.resolve(msg.result || {});
          }
        }
        return;
      }
      if (msg.method) {
        const set = this.listeners.get(`${msg.sessionId || ''}:${msg.method}`);
        if (set) {
          for (const fn of set) {
            try {
              fn(msg.params || {});
            } catch {
              // ignore
            }
          }
        }
      }
    });
  }

  send(method, params = {}, sessionId = undefined) {
    const id = this.nextId;
    this.nextId += 1;
    const payload = { id, method, params };
    if (sessionId) payload.sessionId = sessionId;
    return new Promise((resolve, reject) => {
      const timer = setTimeout(() => {
        this.pending.delete(id);
        reject(new Error(`CDP timeout waiting for ${method}`));
      }, 30_000);
      this.pending.set(id, {
        method,
        resolve: (v) => {
          clearTimeout(timer);
          resolve(v);
        },
        reject: (e) => {
          clearTimeout(timer);
          reject(e);
        },
      });
      this.ws.send(JSON.stringify(payload));
    });
  }

  on(sessionId, method, handler) {
    const key = `${sessionId || ''}:${method}`;
    let set = this.listeners.get(key);
    if (!set) {
      set = new Set();
      this.listeners.set(key, set);
    }
    set.add(handler);
    return () => set.delete(handler);
  }

  async newIsolatedPage(baseUrl, screenshotDir, viewport, capturedHashes) {
    const ctx = await this.send('Target.createBrowserContext', { disposeOnDetach: true });
    const browserContextId = ctx.browserContextId;
    const created = await this.send('Target.createTarget', {
      url: 'about:blank',
      browserContextId,
      width: viewport.width,
      height: viewport.height,
    });
    const targetId = created.targetId;
    const attached = await this.send('Target.attachToTarget', { targetId, flatten: true });
    const page = new CdpPage(
      this,
      attached.sessionId,
      targetId,
      browserContextId,
      baseUrl,
      screenshotDir,
      capturedHashes,
    );
    await page.init(viewport);
    return page;
  }

  async close() {
    try {
      if (this.ws && this.ws.readyState === WebSocket.OPEN) {
        await this.send('Browser.close').catch(() => {});
        this.ws.close();
      }
    } catch {
      // ignore
    }
    if (this.proc && this.proc.exitCode === null) {
      this.proc.kill('SIGTERM');
      await sleep(250);
      if (this.proc.exitCode === null) this.proc.kill('SIGKILL');
    }
  }
}

class CdpPage {
  constructor(browser, sessionId, targetId, browserContextId, baseUrl, screenshotDir, capturedHashes) {
    this.browser = browser;
    this.sessionId = sessionId;
    this.targetId = targetId;
    this.browserContextId = browserContextId;
    this.baseUrl = baseUrl;
    this.baseOrigin = new URL(baseUrl).origin;
    this.screenshotDir = screenshotDir;
    this.capturedHashes = capturedHashes;
    this.pageExceptions = [];
    this.consoleErrors = [];
    this.externalOrigins = [];
    this.failedAssets = [];
    this.allowExpectedNetworkErrors = false;
    this.unsubs = [];
  }

  send(method, params = {}) {
    return this.browser.send(method, params, this.sessionId);
  }

  async init(viewport) {
    await this.send('Page.enable');
    await this.send('Runtime.enable');
    await this.send('Network.enable');
    await this.send('DOM.enable');
    await this.setViewport(viewport.width, viewport.height);

    this.unsubs.push(
      this.browser.on(this.sessionId, 'Runtime.exceptionThrown', (params) => {
        const desc = params?.exceptionDetails?.exception?.description
          || params?.exceptionDetails?.text
          || 'page exception';
        this.pageExceptions.push(desc.slice(0, 240));
      }),
      this.browser.on(this.sessionId, 'Runtime.consoleAPICalled', (params) => {
        if (params.type === 'error' && !this.allowExpectedNetworkErrors) {
          const text = (params.args || []).map((a) => a.value ?? a.description ?? '').join(' ').slice(0, 240);
          this.consoleErrors.push(text);
        }
      }),
      this.browser.on(this.sessionId, 'Network.requestWillBeSent', (params) => {
        const url = params?.request?.url || '';
        if (url.startsWith('http://') || url.startsWith('https://')) {
          try {
            const orig = new URL(url).origin;
            if (orig !== this.baseOrigin) this.externalOrigins.push(orig);
          } catch {
            // ignore
          }
        }
      }),
      this.browser.on(this.sessionId, 'Network.responseReceived', (params) => {
        const url = params?.response?.url || '';
        const status = params?.response?.status || 0;
        const type = params?.type || '';
        if (
          !this.allowExpectedNetworkErrors &&
          status >= 400 &&
          (type === 'Script' || type === 'Stylesheet' || type === 'Document' || url.includes('/app/'))
        ) {
          this.failedAssets.push(`${status} ${url}`);
        }
      }),
    );
  }

  async setViewport(width, height) {
    await this.send('Emulation.setDeviceMetricsOverride', {
      width,
      height,
      deviceScaleFactor: 1,
      mobile: width < 768,
    });
  }

  async navigate(routePath) {
    const url = routePath.startsWith('http') ? routePath : `${this.baseUrl}${routePath}`;
    await this.send('Page.navigate', { url });
    await this.waitForCondition(
      `document.readyState === 'complete' && Boolean(document.querySelector('#root'))`,
      `navigate(${routePath})`,
      15_000,
    );
    await sleep(120);
  }

  async evalJs(expression) {
    const res = await this.send('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true });
    if (res.exceptionDetails) {
      const msg = res.exceptionDetails.exception?.description || res.exceptionDetails.text || 'JS eval error';
      throw new Error(`${currentStepTag}: JS eval error: ${msg}`);
    }
    return res.result ? res.result.value : undefined;
  }

  async waitForCondition(jsExpr, label, timeoutMs = 15_000) {
    const deadline = Date.now() + timeoutMs;
    while (Date.now() < deadline) {
      if (await this.evalJs(`Boolean(${jsExpr})`)) return;
      await sleep(80);
    }
    const diag = await this.evalJs(`({
      path: location.pathname,
      testids: [...document.querySelectorAll('[data-testid]')].slice(0, 50).map((e) => e.getAttribute('data-testid')),
      textSample: (document.body.innerText || '').slice(0, 280),
    })`).catch(() => ({}));
    throw new Error(`${currentStepTag} timeout waiting for ${label}; dom=${JSON.stringify(diag)}`);
  }

  async waitForSelector(selector, timeoutMs = 15_000) {
    await this.waitForCondition(`document.querySelector(${JSON.stringify(selector)})`, selector, timeoutMs);
  }

  async clickWhenEnabled(selector, timeoutMs = 15_000) {
    await this.waitForCondition(
      `(() => { const el = document.querySelector(${JSON.stringify(selector)}); return Boolean(el && !el.disabled); })()`,
      `enabled(${selector})`,
      timeoutMs,
    );
    await this.evalJs(`(() => {
      const el = document.querySelector(${JSON.stringify(selector)});
      if (!el) throw new Error('missing ' + ${JSON.stringify(selector)});
      el.scrollIntoView({ block: 'center', inline: 'nearest' });
      el.click();
    })()`);
    await sleep(100);
  }

  async selectOptionWhenPresent(selector, value, timeoutMs = 15_000) {
    await this.waitForCondition(
      `(() => {
        const el = document.querySelector(${JSON.stringify(selector)});
        if (!el || el.disabled) return false;
        return [...el.options].some((o) => o.value === ${JSON.stringify(value)});
      })()`,
      `select(${selector}=${value})`,
      timeoutMs,
    );
    await this.evalJs(`(() => {
      const el = document.querySelector(${JSON.stringify(selector)});
      const setter = Object.getOwnPropertyDescriptor(window.HTMLSelectElement.prototype, 'value')?.set;
      if (setter) setter.call(el, ${JSON.stringify(value)});
      else el.value = ${JSON.stringify(value)};
      el.dispatchEvent(new Event('input', { bubbles: true }));
      el.dispatchEvent(new Event('change', { bubbles: true }));
    })()`);
    await sleep(140);
  }

  async fillTextField(selector, value, timeoutMs = 15_000) {
    await this.waitForCondition(
      `(() => { const el = document.querySelector(${JSON.stringify(selector)}); return Boolean(el && !el.disabled); })()`,
      `field(${selector})`,
      timeoutMs,
    );
    await this.evalJs(`(() => {
      const el = document.querySelector(${JSON.stringify(selector)});
      if (!el) throw new Error('missing ' + ${JSON.stringify(selector)});
      el.scrollIntoView({ block: 'center', inline: 'nearest' });
      el.focus();
      const proto = el.tagName === 'TEXTAREA'
        ? window.HTMLTextAreaElement.prototype
        : window.HTMLInputElement.prototype;
      const setter = Object.getOwnPropertyDescriptor(proto, 'value')?.set;
      if (setter) setter.call(el, ${JSON.stringify(value)});
      else el.value = ${JSON.stringify(value)};
      el.dispatchEvent(new Event('input', { bubbles: true }));
      el.dispatchEvent(new Event('change', { bubbles: true }));
    })()`);
    await sleep(100);
  }

  async textOf(selector) {
    return this.evalJs(`document.querySelector(${JSON.stringify(selector)})?.textContent?.trim() ?? null`);
  }

  async loginPersona(persona, expectedHomeTestId) {
    await this.navigate('/app/entry');
    await this.waitForSelector('[data-testid="entry-card"]');
    await this.waitForSelector('[data-testid="persona-select"]');
    await this.selectOptionWhenPresent('[data-testid="persona-select"]', persona);
    await this.clickWhenEnabled('[data-testid="entry-submit-btn"]');
    await this.waitForSelector(`[data-testid="${expectedHomeTestId}"]`, 20_000);
    await this.waitForCondition(
      `!document.querySelector('[data-testid="state-loading"]')`,
      `home settled (${expectedHomeTestId})`,
      18_000,
    );
    await sleep(140);
  }

  async loginSyntheticApi(persona) {
    await this.navigate('/app/entry');
    const entryRes = await this.evalJs(`(async () => {
      const r = await fetch('/v2/testing/synthetic-entry', {
        method: 'POST',
        credentials: 'same-origin',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ persona: ${JSON.stringify(persona)} }),
      });
      let json = null;
      try { json = await r.json(); } catch {}
      return { status: r.status, json };
    })()`);
    assert(
      entryRes.status === 200 && typeof entryRes.json?.launch_context === 'string',
      `loginSyntheticApi(${persona}) failed: status=${entryRes.status}`,
    );
    const e = entryRes.json;
    const estRes = await this.browserContractCall(
      'CR-02.session.establish.v1',
      {
        request_id: randId('sess-est'),
        scope: { kind: 'TENANT', tenant_id: e.default_tenant_id || 'proj-alpha' },
        input: { launch_context: e.launch_context, bot_id: e.bot_id, resource_id: e.resource_id },
        idempotency_key: randId('idem-est'),
        expected_version: 1,
      },
      { includeCsrf: false },
    );
    assert(estRes.status === 200 && Boolean(estRes.json?.result?.session_id), `establish failed: ${estRes.status}`);
    await sleep(80);
  }

  async browserContractCall(childId, body, { includeCsrf = true, expectError = false } = {}) {
    const prevAllow = this.allowExpectedNetworkErrors;
    if (expectError) this.allowExpectedNetworkErrors = true;
    try {
      return await this.evalJs(`(async () => {
        const readCookie = (name) => {
          for (const p of (document.cookie || '').split(';')) {
            const i = p.indexOf('=');
            if (i > 0 && p.slice(0, i).trim() === name) return decodeURIComponent(p.slice(i + 1).trim());
          }
          return null;
        };
        const headers = { 'Content-Type': 'application/json', 'X-Contract-Manifest': '2' };
        if (${includeCsrf ? 'true' : 'false'}) {
          const csrf = readCookie('genezis_csrf');
          if (csrf) headers['X-CSRF-Token'] = csrf;
        }
        const res = await fetch('/v2/contracts/' + encodeURIComponent(${JSON.stringify(childId)}), {
          method: 'POST',
          credentials: 'same-origin',
          headers,
          body: JSON.stringify(${JSON.stringify(body)}),
        });
        let json = null;
        try { json = await res.json(); } catch {}
        return { status: res.status, json };
      })()`);
    } finally {
      if (expectError) this.allowExpectedNetworkErrors = prevAllow;
    }
  }

  async waitMigrationSettled() {
    await this.waitForCondition(
      `!document.querySelector('[data-testid="migration-loading-state"]') && Boolean(document.querySelector('[data-testid="migration-view"]')) && Boolean(document.querySelector('[data-testid="migration-coverage-summary"]'))`,
      'migration view settled',
      18_000,
    );
    await sleep(120);
  }

  async assertCleanRuntime(label) {
    assert(this.pageExceptions.length === 0, `${label}: page exceptions: ${this.pageExceptions.join('; ')}`);
    assert(this.consoleErrors.length === 0, `${label}: console errors: ${this.consoleErrors.join('; ')}`);
    assert(this.failedAssets.length === 0, `${label}: failed assets: ${this.failedAssets.join('; ')}`);
    assert(this.externalOrigins.length === 0, `${label}: external origins: ${this.externalOrigins.join('; ')}`);
  }

  async assertNoSecretLeaks(label) {
    const leaks = await this.evalJs(`(() => {
      const bad = [];
      const tokPat = new RegExp(
        ['DEV14', 'TEST:'].join('_') + '|' +
        ['DEV26', 'TEST:'].join('_') + '|' +
        ['DEV27', 'TEST:'].join('_') + '|' +
        ['DEV28', 'TEST:'].join('_') + '|' +
        ['DEV29', 'TEST:'].join('_') + '|' +
        ['DEV30', 'TEST:'].join('_') + '|' +
        ['DEV31', 'TEST:'].join('_') + '|' +
        ['DEV32', 'TEST:'].join('_') + '|' +
        '\\\\b\\\\d{6,}:[A-Za-z0-9_-]{20,}\\\\b',
        'i',
      );
      const pemPat = new RegExp(['-----', 'BEGIN'].join(''), 'i');
      const secPats = [tokPat, /genezis_session/i, /genezis_csrf/i, /postgres(ql)?:\\/\\//i, pemPat];
      for (const [name, store] of [['localStorage', window.localStorage], ['sessionStorage', window.sessionStorage]]) {
        for (let i = 0; i < store.length; i += 1) {
          const k = store.key(i) || '';
          const v = store.getItem(k) || '';
          if (secPats.some((p) => p.test(k) || p.test(v))) bad.push(name + ':SECRET:' + k);
        }
      }
      const bodyText = document.body.innerText || '';
      if (tokPat.test(bodyText) || /genezis_session=/i.test(bodyText) || /postgres(ql)?:\\/\\//i.test(bodyText)) {
        bad.push('DOM_TEXT_SECRET');
      }
      return bad;
    })()`);
    assert(Array.isArray(leaks) && leaks.length === 0, `${label}: leak detected: ${JSON.stringify(leaks)}`);
  }

  async assertNoHorizontalOverflow(label, checkTouchTargets = false) {
    const m = await this.evalJs(`(() => {
      const innerW = window.innerWidth;
      const scrollW = document.documentElement.scrollWidth;
      const boxViolations = [];
      const touchViolations = [];
      for (const el of document.querySelectorAll('main select, main .select, main .card')) {
        const st = window.getComputedStyle(el);
        if (st.display === 'none' || st.visibility === 'hidden') continue;
        const r = el.getBoundingClientRect();
        if (r.width === 0 || r.height === 0) continue;
        const id = el.getAttribute('data-testid') || el.id || el.tagName;
        if (r.right > innerW + 1) boxViolations.push(id + ':right=' + Math.round(r.right) + '>innerW=' + innerW);
      }
      if (${checkTouchTargets ? 'true' : 'false'}) {
        for (const el of document.querySelectorAll('main button.touch-target')) {
          const st = window.getComputedStyle(el);
          if (st.display === 'none' || st.visibility === 'hidden') continue;
          const r = el.getBoundingClientRect();
          if (r.width === 0 || r.height === 0) continue;
          const id = el.getAttribute('data-testid') || el.textContent?.trim()?.slice(0, 20) || 'btn';
          if (r.height < 43) touchViolations.push(id + ':h=' + Math.round(r.height));
        }
      }
      return { scrollW, innerW, boxViolations, touchViolations };
    })()`);
    assert(m.scrollW <= m.innerW + 1, `${label}: overflow scrollW=${m.scrollW} > innerW=${m.innerW}`);
    assert(m.boxViolations.length === 0, `${label}: select/card overflow: ${m.boxViolations.join(', ')}`);
    if (checkTouchTargets) {
      assert(m.touchViolations.length === 0, `${label}: touch target <44px: ${m.touchViolations.join(', ')}`);
    }
  }

  async scrollBelowHeader(selector, { extraGap = 12 } = {}) {
    await this.evalJs(`(() => {
      const el = document.querySelector(${JSON.stringify(selector)});
      if (!el) return;
      const header = document.querySelector('header.app-header') || document.querySelector('[data-testid="app-header"]');
      const h = header ? header.getBoundingClientRect().height : 0;
      const top = Math.max(0, window.scrollY + el.getBoundingClientRect().top - h - ${Number(extraGap)});
      window.scrollTo({ top, behavior: 'instant' });
      const r = el.getBoundingClientRect();
      if (r.top < h - 2 || r.top > window.innerHeight - 40) el.scrollIntoView({ block: 'nearest', inline: 'nearest' });
    })()`);
    await this.evalJs(`new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)))`);
    await sleep(100);
  }

  async captureScreenshot(filename, minW = 320, minH = 320, exactW = null) {
    await this.evalJs(`new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)))`);
    await sleep(100);
    const shot = await this.send('Page.captureScreenshot', { format: 'png', fromSurface: true });
    assert(typeof shot.data === 'string' && shot.data.length > 0, `captureScreenshot(${filename}) empty`);
    const buf = Buffer.from(shot.data, 'base64');
    const { width, height } = parsePngDims(buf, filename);
    assert(width >= minW && height >= minH, `${filename}: dims ${width}x${height} < ${minW}x${minH}`);
    if (exactW !== null) {
      assert(width === exactW, `${filename}: exact width expected ${exactW}, got ${width}`);
    }
    const sha256 = crypto.createHash('sha256').update(buf).digest('hex');
    for (const [prevName, prevHash] of Object.entries(this.capturedHashes)) {
      assert(prevHash !== sha256, `duplicate screenshot SHA-256: ${filename} matches ${prevName}`);
    }
    this.capturedHashes[filename] = sha256;
    fs.mkdirSync(this.screenshotDir, { recursive: true });
    fs.writeFileSync(path.join(this.screenshotDir, filename), buf);
    console.log(`DEV32_SCREENSHOT ${filename} bytes=${buf.length} dims=${width}x${height} sha256=${sha256}`);
    return sha256;
  }

  async close() {
    for (const u of this.unsubs) u();
    this.unsubs = [];
    await this.browser.send('Target.closeTarget', { targetId: this.targetId }).catch(() => {});
    await this.browser.send('Target.disposeBrowserContext', { browserContextId: this.browserContextId }).catch(() => {});
  }
}

// Verbatim Step-Up helper matching `apps/mini-app/e2e/dev26_browser.mjs` L769-819
async function mintDirectStepUpProof(page, scope, intentCommandId, intentTargetId = null) {
  const intentId = randId('intent');
  const challengeId = randId('ch');
  const startInput = {
    intent_id: intentId,
    challenge_id: challengeId,
    intent_command_id: intentCommandId,
  };
  if (intentTargetId) {
    startInput.intent_target_id = intentTargetId;
  }
  const st = await page.browserContractCall('CR-14.assurance.browser.start.v1', {
    request_id: randId('req'),
    scope,
    input: startInput,
    idempotency_key: randId('idem'),
    expected_version: 1,
  });
  assert(st.status === 200 && st.json?.result?.authorization_url, `direct stepup start failed: ${st.status}`);
  const parsed = new URL(st.json.result.authorization_url, page.baseUrl);
  const comp = await page.browserContractCall('CR-14.assurance.browser.complete.v1', {
    request_id: randId('req'),
    scope,
    input: {
      handoff_id: parsed.searchParams.get('handoff_id') || st.json.result.reference_id,
      state_nonce: parsed.searchParams.get('state_nonce') || '',
      browser_receipt_id: parsed.searchParams.get('browser_receipt_id') || '',
    },
    idempotency_key: randId('idem'),
    expected_version: Number(st.json.result.version || 1),
  });
  assert(comp.status === 200 && comp.json?.result?.factor_receipt_id, `direct stepup complete failed: ${comp.status}`);
  const input = {
    challenge_id: comp.json.result.challenge_id,
    factor_receipt_id: comp.json.result.factor_receipt_id,
    intent_command_id: intentCommandId,
    require_approval: false,
  };
  if (intentTargetId) {
    input.intent_target_id = intentTargetId;
  }
  const est = await page.browserContractCall('CR-14.assurance.establish.v1', {
    request_id: randId('req'),
    scope,
    input,
    idempotency_key: randId('idem'),
    expected_version: 1,
  });
  assert(est.status === 200 && est.json?.result?.reference_id, `direct stepup establish failed: ${est.status}`);
  return est.json.result.reference_id;
}

async function createAndCommitPlanViaApi(ownerPage, scope, noticeAt, deadlineAt) {
  const prev = await ownerPage.browserContractCall('CR-06.migration.plan.v1', {
    request_id: randId('req'),
    scope,
    input: {
      intent: 'PREVIEW',
      resource_id: 'res-alpha-1',
      subject_selectors: [...VERIFIED_SUBJECTS, 'subj-dev32-unverified'],
      notice_at: noticeAt,
      deadline_at: deadlineAt,
    },
  });
  assert(
    prev.status === 200 && prev.json?.result?.preview_token && prev.json?.result?.eligible_count === 4,
    `api preview failed: ${prev.status} ${JSON.stringify(prev.json)}`,
  );
  const proof = await mintDirectStepUpProof(ownerPage, scope, 'CR-06.migration.plan.v1', 'res-alpha-1');
  const commit = await ownerPage.browserContractCall('CR-06.migration.plan.v1', {
    request_id: randId('req'),
    scope,
    input: {
      intent: 'COMMIT',
      resource_id: 'res-alpha-1',
      subject_selectors: [...VERIFIED_SUBJECTS, 'subj-dev32-unverified'],
      notice_at: noticeAt,
      deadline_at: deadlineAt,
      preview_token: prev.json.result.preview_token,
      instruction: {
        ru: 'Пройдите онбординг для подтверждения доступа в Alpha Supergroup.',
        en: 'Complete onboarding to confirm your access to Alpha Supergroup.',
      },
    },
    idempotency_key: randId('idem'),
    expected_version: Math.max(1, Number(prev.json.result.entry_policy_revision || 1)),
    security_references: { proof_id: proof },
  });
  assert(commit.status === 200 && commit.json?.result?.migration_id, `api commit failed: ${commit.status} ${JSON.stringify(commit.json)}`);
  return commit.json.result.migration_id;
}

// ============================================================================
// Phase 1: Core Instance #1 (C01..C06 + PNGs 01..06)
// ============================================================================

async function runPhase1(browser, opts) {
  console.log(`DEV32_BROWSER_VERSIONS node=${process.version} chrome=${browser.browserVersion}`);
  const alphaScope = { kind: 'TENANT', tenant_id: 'proj-alpha' };
  const alphaPrimaryScope = { kind: 'TENANT', tenant_id: 'proj-alpha', resource_id: 'res-alpha-1' };
  const betaScope = { kind: 'TENANT', tenant_id: 'proj-beta' };
  const capturedHashes = {};
  const noticeIso = new Date(Date.now() + 3600 * 1000).toISOString().replace(/\.\d{3}Z$/, 'Z');
  const deadlineIso = new Date(Date.now() + 7 * 86400 * 1000).toISOString().replace(/\.\d{3}Z$/, 'Z');

  let plan1Id = '';
  let plan2Id = '';
  let plan3Id = '';
  let plan1UnknownOpIds = [];
  let plan3FirstOpId = '';

  // C01: Launch/CSP + Migration Workspace, RBAC Isolation (mod/member -> 403, proj-beta -> 404), Unverified Excluded
  setStep('C01_MIGRATION_WORKSPACE');
  const htmlRes = await httpJson(`${opts.baseUrl}/app/`, { method: 'GET' });
  assert(htmlRes.status === 200, `C01_HTML expected 200, got ${htmlRes.status}`);
  const csp = htmlRes.headers.get('content-security-policy') || '';
  assert(csp.includes("default-src 'self'") && !csp.includes('unsafe-eval'), 'C01_CSP invalid');
  const spaRes = await httpJson(`${opts.baseUrl}/app/migration`, { method: 'GET' });
  assert(spaRes.status === 200 && (spaRes.headers.get('content-type') || '').includes('text/html'), 'C01_SPA /app/migration');
  const vendorRes = await httpJson(`${opts.baseUrl}/app/vendor/telegram-web-app.js`, { method: 'GET' });
  assert(vendorRes.status === 200 && (vendorRes.headers.get('cache-control') || '').includes('immutable'), 'C01_VENDOR');

  // Member lacks both migration.read and migration.manage -> 403 on projection
  const memDenyPage = await browser.newIsolatedPage(opts.baseUrl, opts.screenshotDir, { width: 390, height: 844 }, capturedHashes);
  try {
    await memDenyPage.loginSyntheticApi('member');
    const r = await memDenyPage.browserContractCall(
      'CR-06.migration.projection.v1',
      { request_id: randId('req'), scope: alphaScope, input: { community_id: 'comm-alpha' } },
      { includeCsrf: false, expectError: true },
    );
    assert(r.status === 403, `C01_MEMBER_DENY expected 403, got ${r.status}`);
  } finally {
    await memDenyPage.close();
  }

  // Moderator has read-only migration.read (projection -> 200 without migration.manage; plan PREVIEW -> 403)
  const modCheckPage = await browser.newIsolatedPage(opts.baseUrl, opts.screenshotDir, { width: 390, height: 844 }, capturedHashes);
  try {
    await modCheckPage.loginSyntheticApi('moderator');
    const modProj = await modCheckPage.browserContractCall(
      'CR-06.migration.projection.v1',
      { request_id: randId('req'), scope: alphaScope, input: { community_id: 'comm-alpha' } },
      { includeCsrf: false },
    );
    const modPerms = modProj.json?.result?.permitted_actions || [];
    assert(
      modProj.status === 200 && !modPerms.includes('migration.manage'),
      `C01_MOD_READONLY expected 200 without migration.manage, got status=${modProj.status} perms=${JSON.stringify(modPerms)}`,
    );
    const modPlanDeny = await modCheckPage.browserContractCall(
      'CR-06.migration.plan.v1',
      {
        request_id: randId('req'),
        scope: alphaPrimaryScope,
        input: {
          intent: 'PREVIEW',
          resource_id: 'res-alpha-1',
          subject_selectors: [...VERIFIED_SUBJECTS],
          notice_at: noticeIso,
          deadline_at: deadlineIso,
        },
      },
      { expectError: true },
    );
    assert(modPlanDeny.status === 403, `C01_MOD_PLAN_DENY expected 403, got ${modPlanDeny.status}`);
  } finally {
    await modCheckPage.close();
  }

  const ownerPage = await browser.newIsolatedPage(opts.baseUrl, opts.screenshotDir, { width: 390, height: 844 }, capturedHashes);
  try {
    await ownerPage.loginPersona('owner', 'home-owner');
    const betaDeny = await ownerPage.browserContractCall(
      'CR-06.migration.projection.v1',
      { request_id: randId('req'), scope: betaScope, input: { community_id: 'comm-beta' } },
      { includeCsrf: false, expectError: true },
    );
    assert(betaDeny.status === 404 && betaDeny.json?.code === 'NOT_FOUND', `C01_BETA_ISOLATION expected 404, got ${betaDeny.status}`);

    await ownerPage.clickWhenEnabled('[data-testid="nav-migration"]');
    await ownerPage.waitMigrationSettled();
    await ownerPage.waitForSelector('[data-testid="migration-planner-panel"]');

    const unverifiedDisabled = await ownerPage.evalJs(
      `Boolean(document.querySelector('[data-testid="migration-candidate-toggle-subj-dev32-unverified"]')?.disabled)`,
    );
    const exemptDisabled = await ownerPage.evalJs(
      `Boolean(document.querySelector('[data-testid="migration-candidate-toggle-subj-dev32-exempt"]')?.disabled)`,
    );
    assert(unverifiedDisabled && exemptDisabled, `C01_UNVERIFIED_EXEMPT_DISABLED expected true, got unv=${unverifiedDisabled} ex=${exemptDisabled}`);

    await ownerPage.scrollBelowHeader('[data-testid="migration-coverage-summary"]', { extraGap: 8 });
    await ownerPage.captureScreenshot('01_migration_workspace.png', 320, 320);
    console.log('DEV32_CRITERION_01=PASS');

    // C02: PREVIEW (omitting idempotency/expected_version/security_references) + COMMIT (Step-Up 403/409 replay)
    setStep('C02_PLAN_PREVIEW_COMMIT');
    await ownerPage.fillTextField('[data-testid="migration-notice-input"]', noticeIso);
    await ownerPage.fillTextField('[data-testid="migration-deadline-input"]', deadlineIso);
    await ownerPage.clickWhenEnabled('[data-testid="migration-preview-btn"]');
    await ownerPage.waitForSelector('[data-testid="migration-preview-summary"]', 15_000);

    // Direct PREVIEW check confirming verified cohort only & honest coverage_state
    const prevCheck = await ownerPage.browserContractCall('CR-06.migration.plan.v1', {
      request_id: randId('req'),
      scope: alphaPrimaryScope,
      input: {
        intent: 'PREVIEW',
        resource_id: 'res-alpha-1',
        subject_selectors: [...VERIFIED_SUBJECTS, 'subj-dev32-unverified'],
        notice_at: noticeIso,
        deadline_at: deadlineIso,
      },
    });
    assert(
      prevCheck.status === 200
        && prevCheck.json?.result?.eligible_count === 4
        && prevCheck.json?.result?.unverified_count >= 1
        && ['PARTIAL', 'UNKNOWN'].includes(prevCheck.json?.result?.coverage_state),
      `C02_PREVIEW_API mismatch: ${JSON.stringify(prevCheck.json)}`,
    );

    // COMMIT without Step-Up proof -> 403 STEP_UP_REQUIRED
    const noProofCommit = await ownerPage.browserContractCall(
      'CR-06.migration.plan.v1',
      {
        request_id: randId('req'),
        scope: alphaPrimaryScope,
        input: {
          intent: 'COMMIT',
          resource_id: 'res-alpha-1',
          subject_selectors: [...VERIFIED_SUBJECTS, 'subj-dev32-unverified'],
          notice_at: noticeIso,
          deadline_at: deadlineIso,
          preview_token: prevCheck.json.result.preview_token,
          instruction: { ru: 'Пройдите онбординг.', en: 'Complete onboarding.' },
        },
        idempotency_key: randId('idem'),
        expected_version: Math.max(1, Number(prevCheck.json.result.entry_policy_revision || 1)),
      },
      { expectError: true },
    );
    assert(noProofCommit.status === 403, `C02_NO_PROOF expected 403, got ${noProofCommit.status}`);

    // Mint Step-Up proof for COMMIT via UI -> creates Plan #1 (DRAFT)
    const commitProof = await mintDirectStepUpProof(ownerPage, alphaPrimaryScope, 'CR-06.migration.plan.v1', 'res-alpha-1');
    await ownerPage.fillTextField('[data-testid="migration-commit-stepup-input"]', commitProof);
    await ownerPage.clickWhenEnabled('[data-testid="migration-commit-btn"]');
    await ownerPage.waitForSelector('[data-testid="migration-lifecycle-panel"]', 15_000);
    await ownerPage.waitForCondition(
      `Boolean(document.querySelector('[data-testid="migration-active-state"]')) && /DRAFT|Черновик/i.test(document.querySelector('[data-testid="migration-active-state"]')?.textContent || '')`,
      'plan 1 committed as DRAFT',
      15_000,
    );

    const projAfterCommit = await ownerPage.browserContractCall(
      'CR-06.migration.projection.v1',
      { request_id: randId('req'), scope: alphaScope, input: { community_id: 'comm-alpha' } },
      { includeCsrf: false },
    );
    assert(projAfterCommit.status === 200 && projAfterCommit.json?.result?.active_plan?.migration_id, 'C02_ACTIVE_PLAN_MISSING');
    plan1Id = projAfterCommit.json.result.active_plan.migration_id;
    const cohortSubjects = (projAfterCommit.json.result.cohort_items || []).map((c) => c.subject_id);
    assert(cohortSubjects.length === 4 && !cohortSubjects.includes('subj-dev32-unverified'), `C02_COHORT_INVALID: ${JSON.stringify(cohortSubjects)}`);

    // Replay consumed commitProof -> 409
    const replayCommit = await ownerPage.browserContractCall(
      'CR-06.migration.plan.v1',
      {
        request_id: randId('req'),
        scope: alphaPrimaryScope,
        input: {
          intent: 'COMMIT',
          resource_id: 'res-alpha-1',
          subject_selectors: [...VERIFIED_SUBJECTS, 'subj-dev32-unverified'],
          notice_at: noticeIso,
          deadline_at: deadlineIso,
          preview_token: prevCheck.json.result.preview_token,
          instruction: { ru: 'Повтор.', en: 'Replay.' },
        },
        idempotency_key: randId('idem'),
        expected_version: Math.max(1, Number(prevCheck.json.result.entry_policy_revision || 1)),
        security_references: { proof_id: commitProof },
      },
      { expectError: true },
    );
    assert(replayCommit.status === 409, `C02_REPLAY expected 409, got ${replayCommit.status}`);

    await ownerPage.scrollBelowHeader('[data-testid="migration-planner-panel"]', { extraGap: 10 });
    await ownerPage.captureScreenshot('02_migration_plan_commit.png', 320, 320);
    console.log('DEV32_CRITERION_02=PASS');

    // C03: ACTIVATE (preview_token + Step-Up -> RUNNING), GRACE_NOT_COMPLETE 409, ENFORCEMENT_NOT_AUTHORIZED 409, Notice Batch Step
    setStep('C03_ACTIVATE_AND_NOTICE_STEP');
    const actProof = await mintDirectStepUpProof(ownerPage, alphaScope, 'CR-06.migration.start.v1', plan1Id);
    await ownerPage.fillTextField('[data-testid="migration-lifecycle-stepup-input"]', actProof);
    await ownerPage.clickWhenEnabled('[data-testid="migration-activate-btn"]');
    await ownerPage.waitForCondition(
      `/RUNNING|Выполняется/i.test(document.querySelector('[data-testid="migration-active-state"]')?.textContent || '')`,
      'plan 1 activated RUNNING',
      15_000,
    );

    // Pre-grace AUTHORIZE_ENFORCEMENT must fail with 409 GRACE_NOT_COMPLETE
    const preEnfRead = await ownerPage.browserContractCall(
      'CR-06.migration.read.v1',
      { request_id: randId('req'), scope: alphaScope, input: { migration_id: plan1Id, preview_for: 'AUTHORIZE_ENFORCEMENT' } },
      { includeCsrf: false },
    );
    const preEnfToken = preEnfRead.json?.result?.preview?.preview_token || 'tok-pre-grace';
    const preEnfProof = await mintDirectStepUpProof(ownerPage, alphaScope, 'CR-06.migration.start.v1', plan1Id);
    const graceErr = await ownerPage.browserContractCall(
      'CR-06.migration.start.v1',
      {
        request_id: randId('req'),
        scope: alphaScope,
        input: { intent: 'AUTHORIZE_ENFORCEMENT', migration_id: plan1Id, preview_token: preEnfToken },
        idempotency_key: randId('idem'),
        expected_version: Number(preEnfRead.json?.result?.version || 2),
        security_references: { proof_id: preEnfProof },
      },
      { expectError: true },
    );
    assert(graceErr.status === 409 && graceErr.json?.code === 'GRACE_NOT_COMPLETE', `C03_GRACE_GUARD expected 409 GRACE_NOT_COMPLETE, got ${graceErr.status} ${graceErr.json?.code}`);

    // Step with advance_phase=ENFORCING before authorization -> 409 ENFORCEMENT_NOT_AUTHORIZED
    const enfStepErr = await ownerPage.browserContractCall(
      'CR-06.migration.step.v1',
      {
        request_id: randId('req'),
        scope: alphaScope,
        input: { migration_id: plan1Id, batch_size: 1, advance_phase: 'ENFORCING', simulate_outcome: 'UNKNOWN' },
        idempotency_key: randId('idem'),
        expected_version: Number(preEnfRead.json?.result?.version || 2),
      },
      { expectError: true },
    );
    assert(enfStepErr.status === 409 && enfStepErr.json?.code === 'ENFORCEMENT_NOT_AUTHORIZED', `C03_ENF_STEP_GUARD expected 409 ENFORCEMENT_NOT_AUTHORIZED, got ${enfStepErr.status} ${enfStepErr.json?.code}`);

    // Execute UI notice batch step (default UNKNOWN, batch_size=2 -> cursor=2)
    await ownerPage.selectOptionWhenPresent('[data-testid="migration-step-outcome-select"]', 'UNKNOWN');
    await ownerPage.clickWhenEnabled('[data-testid="migration-step-btn"]');
    await ownerPage.waitForCondition(
      `(() => { const c = document.querySelector('[data-testid="migration-active-cursor"]')?.textContent || ''; return /\\b2\\b/.test(c); })()`,
      'cursor advanced to 2',
      15_000,
    );
    await ownerPage.waitForSelector('[data-testid="migration-cohort-list"]');
    await ownerPage.scrollBelowHeader('[data-testid="migration-lifecycle-panel"]', { extraGap: 10 });
    await ownerPage.captureScreenshot('03_migration_running_notice.png', 320, 320);
    console.log('DEV32_CRITERION_03=PASS');

    // C04: PAUSE -> CAS 409 -> RESUME (fresh preview_token + Step-Up), preserving exact cursor & op IDs
    setStep('C04_PAUSE_AND_RESUME');
    const beforePause = await ownerPage.browserContractCall(
      'CR-06.migration.read.v1',
      { request_id: randId('req'), scope: alphaScope, input: { migration_id: plan1Id } },
      { includeCsrf: false },
    );
    const opsBeforePause = (beforePause.json?.result?.items || []).map((it) => it.operation_id).filter(Boolean);
    assert(beforePause.json?.result?.last_committed_ordinal === 2 && opsBeforePause.length === 2, `C04_PRE_PAUSE invalid: ${JSON.stringify(beforePause.json?.result)}`);

    const pauseProof = await mintDirectStepUpProof(ownerPage, alphaScope, 'CR-06.migration.pause.v1', plan1Id);
    await ownerPage.fillTextField('[data-testid="migration-lifecycle-stepup-input"]', pauseProof);
    await ownerPage.clickWhenEnabled('[data-testid="migration-pause-btn"]');
    await ownerPage.waitForCondition(
      `/PAUSED|На паузе/i.test(document.querySelector('[data-testid="migration-active-state"]')?.textContent || '')`,
      'plan 1 paused',
      15_000,
    );

    // Stale CAS on resume -> 409 VERSION_CONFLICT
    const resTokRead = await ownerPage.browserContractCall(
      'CR-06.migration.read.v1',
      { request_id: randId('req'), scope: alphaScope, input: { migration_id: plan1Id, preview_for: 'RESUME' } },
      { includeCsrf: false },
    );
    const staleResProof = await mintDirectStepUpProof(ownerPage, alphaScope, 'CR-06.migration.resume.v1', plan1Id);
    const staleRes = await ownerPage.browserContractCall(
      'CR-06.migration.resume.v1',
      {
        request_id: randId('req'),
        scope: alphaScope,
        input: { migration_id: plan1Id, preview_token: resTokRead.json?.result?.preview?.preview_token },
        idempotency_key: randId('idem'),
        expected_version: 99,
        security_references: { proof_id: staleResProof },
      },
      { expectError: true },
    );
    assert(staleRes.status === 409 && staleRes.json?.code === 'VERSION_CONFLICT', `C04_CAS expected 409 VERSION_CONFLICT, got ${staleRes.status} ${staleRes.json?.code}`);

    // Resume via UI with fresh Step-Up
    const resProof = await mintDirectStepUpProof(ownerPage, alphaScope, 'CR-06.migration.resume.v1', plan1Id);
    await ownerPage.fillTextField('[data-testid="migration-lifecycle-stepup-input"]', resProof);
    await ownerPage.clickWhenEnabled('[data-testid="migration-resume-btn"]');
    await ownerPage.waitForCondition(
      `/RUNNING|Выполняется/i.test(document.querySelector('[data-testid="migration-active-state"]')?.textContent || '')`,
      'plan 1 resumed RUNNING',
      15_000,
    );

    const afterResume = await ownerPage.browserContractCall(
      'CR-06.migration.read.v1',
      { request_id: randId('req'), scope: alphaScope, input: { migration_id: plan1Id } },
      { includeCsrf: false },
    );
    const opsAfterResume = (afterResume.json?.result?.items || []).map((it) => it.operation_id).filter(Boolean);
    assert(
      afterResume.json?.result?.last_committed_ordinal === 2
        && JSON.stringify(opsAfterResume) === JSON.stringify(opsBeforePause),
      `C04_CURSOR_DRIFT: before=${JSON.stringify(opsBeforePause)} after=${JSON.stringify(opsAfterResume)}`,
    );

    await ownerPage.scrollBelowHeader('[data-testid="migration-lifecycle-panel"]', { extraGap: 10 });
    await ownerPage.captureScreenshot('04_migration_pause_resume.png', 320, 320);
    console.log('DEV32_CRITERION_04=PASS');

    // C05: Post-Grace AUTHORIZE_ENFORCEMENT (preview_token + Step-Up) & CR-10.operation.read.v1
    setStep('C05_AUTHORIZE_ENFORCEMENT');
    const authProof = await mintDirectStepUpProof(ownerPage, alphaScope, 'CR-06.migration.start.v1', plan1Id);
    await ownerPage.fillTextField('[data-testid="migration-lifecycle-stepup-input"]', authProof);
    await ownerPage.clickWhenEnabled('[data-testid="migration-authorize-btn"]');
    await ownerPage.waitForCondition(
      `(() => { const t = document.querySelector('[data-testid="migration-enforcement-badge"]')?.textContent || ''; return /авториз|authorized|разреш/i.test(t) && !/не авториз|not authorized/i.test(t); })()`,
      'enforcement authorized badge',
      15_000,
    );

    const readEnf = await ownerPage.browserContractCall(
      'CR-06.migration.read.v1',
      { request_id: randId('req'), scope: alphaScope, input: { migration_id: plan1Id } },
      { includeCsrf: false },
    );
    assert(readEnf.status === 200 && readEnf.json?.result?.enforcement_authorized === true, `C05_ENF_STATE failed: ${JSON.stringify(readEnf.json?.result)}`);
    const opRead1 = await ownerPage.browserContractCall(
      'CR-10.operation.read.v1',
      { request_id: randId('req'), scope: alphaPrimaryScope, input: { operation_id: opsBeforePause[0] } },
      { includeCsrf: false },
    );
    assert(opRead1.status === 200 && opRead1.json?.result?.state === 'UNKNOWN', `C05_OP_READ expected UNKNOWN, got ${JSON.stringify(opRead1.json)}`);

    await ownerPage.scrollBelowHeader('[data-testid="migration-enforcement-badge"]', { extraGap: 12 });
    await ownerPage.captureScreenshot('05_enforcement_authorized.png', 320, 320);
    console.log('DEV32_CRITERION_05=PASS');

    // C06: Step Remaining -> FINISH (COMPLETED with UNKNOWN ops preserved!) + Terminal 409 + Plan #2 CANCEL + Plan #3 PAUSED for Restart
    setStep('C06_FINISH_UNKNOWN_AND_CANCEL');
    await ownerPage.clickWhenEnabled('[data-testid="migration-step-btn"]');
    await ownerPage.waitForCondition(
      `(() => { const c = document.querySelector('[data-testid="migration-active-cursor"]')?.textContent || ''; return /\\b4\\b/.test(c); })()`,
      'cursor advanced to 4',
      15_000,
    );

    const finProof = await mintDirectStepUpProof(ownerPage, alphaScope, 'CR-06.migration.finish.v1', plan1Id);
    await ownerPage.fillTextField('[data-testid="migration-lifecycle-stepup-input"]', finProof);
    await ownerPage.clickWhenEnabled('[data-testid="migration-finish-btn"]');
    await ownerPage.waitForCondition(
      `/COMPLETED|Заверш/i.test(document.querySelector('[data-testid="migration-active-state"]')?.textContent || '')`,
      'plan 1 COMPLETED',
      15_000,
    );
    await ownerPage.waitForSelector('[data-testid="migration-unknown-preserved-notice"]', 15_000);

    const readFin = await ownerPage.browserContractCall(
      'CR-06.migration.read.v1',
      { request_id: randId('req'), scope: alphaScope, input: { migration_id: plan1Id } },
      { includeCsrf: false },
    );
    const finItems = readFin.json?.result?.items || [];
    plan1UnknownOpIds = finItems.filter((it) => it.state === 'UNKNOWN' && it.operation_id).map((it) => it.operation_id);
    assert(
      readFin.status === 200
        && readFin.json?.result?.state === 'COMPLETED'
        && plan1UnknownOpIds.length === 4,
      `C06_UNKNOWN_PRESERVED mismatch: state=${readFin.json?.result?.state} ops=${plan1UnknownOpIds.length}`,
    );

    // Terminal 409 INVALID_STATE on COMPLETED plan
    const termProof = await mintDirectStepUpProof(ownerPage, alphaScope, 'CR-06.migration.cancel.v1', plan1Id);
    const termErr = await ownerPage.browserContractCall(
      'CR-06.migration.cancel.v1',
      {
        request_id: randId('req'),
        scope: alphaScope,
        input: { migration_id: plan1Id, reason_code: 'TERMINAL_CHECK' },
        idempotency_key: randId('idem'),
        expected_version: Number(readFin.json.result.version),
        security_references: { proof_id: termProof },
      },
      { expectError: true },
    );
    assert(termErr.status === 409 && termErr.json?.code === 'INVALID_STATE', `C06_TERMINAL expected 409 INVALID_STATE, got ${termErr.status}`);

    await ownerPage.scrollBelowHeader('[data-testid="migration-unknown-preserved-notice"]', { extraGap: 12 });
    await ownerPage.captureScreenshot('06_migration_finished_unknown_ops.png', 320, 320);

    // Plan #2: Commit -> CANCEL (CANCELLED)
    plan2Id = await createAndCommitPlanViaApi(ownerPage, alphaPrimaryScope, noticeIso, deadlineIso);
    const cancelProof = await mintDirectStepUpProof(ownerPage, alphaScope, 'CR-06.migration.cancel.v1', plan2Id);
    const cancelRes = await ownerPage.browserContractCall('CR-06.migration.cancel.v1', {
      request_id: randId('req'),
      scope: alphaScope,
      input: { migration_id: plan2Id, reason_code: 'OPERATOR_ABORTED' },
      idempotency_key: randId('idem'),
      expected_version: 1,
      security_references: { proof_id: cancelProof },
    });
    assert(cancelRes.status === 200 && cancelRes.json?.result?.state === 'CANCELLED', `C06_CANCEL failed: ${cancelRes.status}`);

    // Plan #3: Commit -> ACTIVATE -> Step 1 (cursor=1, CONFIRMED) -> PAUSE (ready for post-SIGTERM C07 resume!)
    plan3Id = await createAndCommitPlanViaApi(ownerPage, alphaPrimaryScope, noticeIso, deadlineIso);
    const p3Read = await ownerPage.browserContractCall(
      'CR-06.migration.read.v1',
      { request_id: randId('req'), scope: alphaScope, input: { migration_id: plan3Id, preview_for: 'ACTIVATE' } },
      { includeCsrf: false },
    );
    const p3ActProof = await mintDirectStepUpProof(ownerPage, alphaScope, 'CR-06.migration.start.v1', plan3Id);
    const p3Act = await ownerPage.browserContractCall('CR-06.migration.start.v1', {
      request_id: randId('req'),
      scope: alphaScope,
      input: { intent: 'ACTIVATE', migration_id: plan3Id, preview_token: p3Read.json.result.preview.preview_token },
      idempotency_key: randId('idem'),
      expected_version: 1,
      security_references: { proof_id: p3ActProof },
    });
    assert(p3Act.status === 200 && p3Act.json?.result?.state === 'RUNNING', `C06_P3_ACT failed: ${p3Act.status}`);

    const p3Step = await ownerPage.browserContractCall('CR-06.migration.step.v1', {
      request_id: randId('req'),
      scope: alphaScope,
      input: { migration_id: plan3Id, batch_size: 1, simulate_outcome: 'CONFIRMED' },
      idempotency_key: randId('idem'),
      expected_version: Number(p3Act.json.result.version),
    });
    assert(
      p3Step.status === 200
        && p3Step.json?.result?.last_committed_ordinal === 1
        && (p3Step.json?.result?.created_operation_ids || []).length === 1,
      `C06_P3_STEP failed: ${JSON.stringify(p3Step.json)}`,
    );
    plan3FirstOpId = p3Step.json.result.created_operation_ids[0];

    const p3PauseProof = await mintDirectStepUpProof(ownerPage, alphaScope, 'CR-06.migration.pause.v1', plan3Id);
    const p3Pause = await ownerPage.browserContractCall('CR-06.migration.pause.v1', {
      request_id: randId('req'),
      scope: alphaScope,
      input: { migration_id: plan3Id },
      idempotency_key: randId('idem'),
      expected_version: Number(p3Step.json.result.version),
      security_references: { proof_id: p3PauseProof },
    });
    assert(p3Pause.status === 200 && p3Pause.json?.result?.state === 'PAUSED', `C06_P3_PAUSE failed: ${p3Pause.status}`);

    await ownerPage.assertCleanRuntime('C01_06_OWNER');
    await ownerPage.assertNoSecretLeaks('C01_06_OWNER');
    console.log('DEV32_CRITERION_06=PASS');
  } finally {
    await ownerPage.close();
  }

  fs.mkdirSync(path.dirname(opts.stateFile), { recursive: true });
  fs.writeFileSync(
    opts.stateFile,
    JSON.stringify({ plan1Id, plan2Id, plan3Id, plan1UnknownOpIds, plan3FirstOpId, capturedHashes }),
    { mode: 0o600 },
  );
}

// ============================================================================
// Phase 2: Core Instance #2 on Fresh Port After SIGTERM Restart (C07..C10 + PNGs 07..10)
// ============================================================================

async function runPhase2(browser, opts) {
  setStep('C07_POST_RESTART_RESUME');
  assert(fs.existsSync(opts.stateFile), 'Phase 2 requires state file from Phase 1');
  const persisted = JSON.parse(fs.readFileSync(opts.stateFile, 'utf8'));
  const alphaScope = { kind: 'TENANT', tenant_id: 'proj-alpha' };
  const alphaPrimaryScope = { kind: 'TENANT', tenant_id: 'proj-alpha', resource_id: 'res-alpha-1' };
  const capturedHashes = { ...(persisted.capturedHashes || {}) };

  const owner2 = await browser.newIsolatedPage(opts.baseUrl, opts.screenshotDir, { width: 390, height: 844 }, capturedHashes);
  try {
    await owner2.loginPersona('owner', 'home-owner');

    // Verify Plan #1 COMPLETED + UNKNOWN operations still preserved post-restart
    const p1Post = await owner2.browserContractCall(
      'CR-06.migration.read.v1',
      { request_id: randId('req'), scope: alphaScope, input: { migration_id: persisted.plan1Id } },
      { includeCsrf: false },
    );
    assert(
      p1Post.status === 200
        && p1Post.json?.result?.state === 'COMPLETED'
        && (p1Post.json?.result?.items || []).filter((it) => it.state === 'UNKNOWN').length === 4,
      `C07_P1_POST mismatch: ${JSON.stringify(p1Post.json?.result)}`,
    );
    const opPost = await owner2.browserContractCall(
      'CR-10.operation.read.v1',
      { request_id: randId('req'), scope: alphaPrimaryScope, input: { operation_id: persisted.plan1UnknownOpIds[0] } },
      { includeCsrf: false },
    );
    assert(opPost.status === 200 && opPost.json?.result?.state === 'UNKNOWN', `C07_OP_UNKNOWN_POST failed: ${JSON.stringify(opPost.json)}`);

    // Verify Plan #2 CANCELLED post-restart
    const p2Post = await owner2.browserContractCall(
      'CR-06.migration.read.v1',
      { request_id: randId('req'), scope: alphaScope, input: { migration_id: persisted.plan2Id } },
      { includeCsrf: false },
    );
    assert(p2Post.status === 200 && p2Post.json?.result?.state === 'CANCELLED', `C07_P2_POST failed: ${p2Post.status}`);

    // Navigate to /app/migration, select PAUSED Plan #3, resume via UI at exact cursor=1, step to cursor=3 (0 dupes!)
    await owner2.clickWhenEnabled('[data-testid="nav-migration"]');
    await owner2.waitMigrationSettled();
    await owner2.clickWhenEnabled(`[data-testid="migration-plan-tab-${persisted.plan3Id}"]`);
    await owner2.waitForCondition(
      `/PAUSED|На паузе/i.test(document.querySelector('[data-testid="migration-active-state"]')?.textContent || '')`,
      'plan 3 PAUSED post-restart',
      15_000,
    );

    const p3ResProof = await mintDirectStepUpProof(owner2, alphaScope, 'CR-06.migration.resume.v1', persisted.plan3Id);
    await owner2.fillTextField('[data-testid="migration-lifecycle-stepup-input"]', p3ResProof);
    await owner2.clickWhenEnabled('[data-testid="migration-resume-btn"]');
    await owner2.waitForCondition(
      `/RUNNING|Выполняется/i.test(document.querySelector('[data-testid="migration-active-state"]')?.textContent || '')`,
      'plan 3 resumed RUNNING post-restart',
      15_000,
    );

    // Step batch of 2 -> cursor advances 1 -> 3 without duplicating ordinal 1!
    await owner2.clickWhenEnabled('[data-testid="migration-step-btn"]');
    await owner2.waitForCondition(
      `(() => { const c = document.querySelector('[data-testid="migration-active-cursor"]')?.textContent || ''; return /\\b3\\b/.test(c); })()`,
      'plan 3 cursor advanced to 3 post-restart',
      15_000,
    );

    const p3After = await owner2.browserContractCall(
      'CR-06.migration.read.v1',
      { request_id: randId('req'), scope: alphaScope, input: { migration_id: persisted.plan3Id } },
      { includeCsrf: false },
    );
    const p3Items = p3After.json?.result?.items || [];
    const p3Ops = p3Items.map((it) => it.operation_id).filter(Boolean);
    assert(
      p3After.status === 200
        && p3After.json?.result?.last_committed_ordinal === 3
        && p3Ops.length === 3
        && new Set(p3Ops).size === 3
        && p3Ops[0] === persisted.plan3FirstOpId,
      `C07_P3_DEDUP_POST mismatch: cursor=${p3After.json?.result?.last_committed_ordinal} ops=${JSON.stringify(p3Ops)}`,
    );

    await owner2.scrollBelowHeader('[data-testid="migration-lifecycle-panel"]', { extraGap: 10 });
    await owner2.captureScreenshot('07_post_restart_resume.png', 320, 320);
    console.log('DEV32_CRITERION_07=PASS');

    // C08: Exact 320x640 Mobile Layout, Zero Horizontal Overflow, >= 44px Touch Targets
    setStep('C08_MOBILE_320PX');
    await owner2.setViewport(320, 640);
    await sleep(160);
    await owner2.assertNoHorizontalOverflow('C08_320PX', true);
    await owner2.evalJs(`window.scrollTo(0, 0)`);
    await sleep(120);
    await owner2.captureScreenshot('08_mobile_320px.png', 320, 320, 320);
    console.log('DEV32_CRITERION_08=PASS');

    // C09: Desktop 1280x800 Layout + Keyboard Tab Focus + Offline Banner Recovery
    setStep('C09_DESKTOP_TAB_OFFLINE');
    await owner2.setViewport(1280, 800);
    await sleep(160);
    await owner2.assertNoHorizontalOverflow('C09_DESKTOP', false);
    await owner2.evalJs(`document.body.focus()`);
    const focused = [];
    for (let i = 0; i < 6; i += 1) {
      await owner2.send('Input.dispatchKeyEvent', { type: 'keyDown', key: 'Tab', code: 'Tab', windowsVirtualKeyCode: 9 });
      await owner2.send('Input.dispatchKeyEvent', { type: 'keyUp', key: 'Tab', code: 'Tab', windowsVirtualKeyCode: 9 });
      const active = await owner2.evalJs(`document.activeElement?.getAttribute('data-testid') || document.activeElement?.tagName || ''`);
      if (active) focused.push(active);
    }
    assert(new Set(focused).size >= 2, `C09_TAB_FOCUS insufficient: ${JSON.stringify(focused)}`);
    await owner2.evalJs(`window.scrollTo(0, 0)`);
    await sleep(120);
    await owner2.captureScreenshot('09_desktop_migration.png', 1200, 600);

    owner2.allowExpectedNetworkErrors = true;
    try {
      await owner2.send('Network.emulateNetworkConditions', { offline: true, latency: 0, downloadThroughput: 0, uploadThroughput: 0 });
      await owner2.clickWhenEnabled('[data-testid="migration-refresh-btn"]');
      await owner2.waitForSelector('[data-testid="migration-offline-banner"]', 12_000);
    } finally {
      await owner2.send('Network.emulateNetworkConditions', { offline: false, latency: 0, downloadThroughput: -1, uploadThroughput: -1 });
      owner2.allowExpectedNetworkErrors = false;
    }
    await owner2.clickWhenEnabled('[data-testid="migration-refresh-btn"]');
    await owner2.waitMigrationSettled();
    console.log('DEV32_CRITERION_09=PASS');

    // C10: Pure English Locale (0 Cyrillic, 0 raw i18n keys) + Matrix JSON
    setStep('C10_ENGLISH_AND_MATRIX');
    await owner2.setViewport(390, 844);
    await sleep(140);
    await owner2.clickWhenEnabled('[data-testid="lang-quick-toggle"]');
    await owner2.waitForCondition(
      `(() => {
        const b = document.querySelector('[data-testid="lang-quick-toggle"]');
        const txt = document.querySelector('[data-testid="migration-view"]')?.innerText || '';
        return Boolean(b && !b.disabled && txt.length > 40 && !/[А-Яа-яЁё]/.test(txt));
      })()`,
      'EN migration view settled with 0 Cyrillic',
      15_000,
    );
    const enText = await owner2.evalJs(`document.querySelector('[data-testid="migration-view"]')?.innerText || ''`);
    assert(!/[А-Яа-яЁё]/.test(enText), 'C10_EN_CYRILLIC leaked in migration-view');
    assert(!/\bmigration\.[a-z]+\.[a-z]+/i.test(enText), 'C10_EN_RAW_KEY leaked in migration-view');
    await owner2.evalJs(`window.scrollTo(0, 0)`);
    await sleep(120);
    await owner2.captureScreenshot('10_english_migration.png', 320, 320);

    await owner2.assertCleanRuntime('C07_10_OWNER');
    await owner2.assertNoSecretLeaks('C07_10_OWNER');
  } finally {
    await owner2.close();
  }

  for (const name of REQUIRED_SCREENSHOTS) {
    assert(Boolean(capturedHashes[name]), `C10_PNG_MISSING ${name}`);
    assert(fs.existsSync(path.join(opts.screenshotDir, name)), `C10_PNG_DISK ${name}`);
  }
  assert(new Set(Object.values(capturedHashes)).size === 10, 'C10_PNG_DISTINCT expected 10 distinct SHA-256 hashes');

  const matrixPayload = {
    features: {
      'FC-ENTRY-MIGRATION': 'PASS',
    },
    restart_persisted: true,
    unknown_ops_preserved: true,
    scenarios_count: 10,
    matrix: {
      c01_workspace_rbac_tenant_isolation_unverified_excluded: 'PASS',
      c02_plan_preview_commit_stepup_and_replay_409: 'PASS',
      c03_activate_grace_guard_409_and_notice_step: 'PASS',
      c04_pause_cas_409_resume_preserves_cursor_and_ops: 'PASS',
      c05_post_grace_authorize_enforcement_and_op_read: 'PASS',
      c06_finish_preserves_unknown_ops_and_cancel_terminal_409: 'PASS',
      c07_post_restart_pg_resume_zero_dupes_zero_unverified: 'PASS',
      c08_mobile_320px_zero_overflow_touch_targets: 'PASS',
      c09_desktop_1280px_tab_focus_and_offline_banner: 'PASS',
      c10_english_locale_clean_runtime_and_10_pngs: 'PASS',
    },
  };
  console.log(`DEV32_MIGRATION_MATRIX_JSON=${JSON.stringify(matrixPayload)}`);
  console.log('DEV32_CRITERION_10=PASS');
  console.log('TELEGRAM_LIVE_GUI_NOT_RUN=true');
}

async function main() {
  const opts = parseArgs(process.argv);
  const _adapterToken = readAdapterToken(opts.adapterSecretFile);
  const chromePath = findChromeBinary(opts.chromeBin);
  const debugPort = await allocateLoopbackPort();
  const userDataDir = path.join(
    path.dirname(opts.stateFile),
    `chrome-profile-dev32-p${opts.phase}-${crypto.randomBytes(4).toString('hex')}`,
  );
  fs.mkdirSync(userDataDir, { recursive: true, mode: 0o700 });

  const browser = new CdpBrowser(chromePath, debugPort, userDataDir);
  try {
    await browser.launch();
    if (opts.phase === 1) {
      await runPhase1(browser, opts);
    } else {
      await runPhase2(browser, opts);
    }
  } finally {
    await browser.close();
  }
}

main().catch((err) => {
  const msg = err instanceof Error ? err.message : String(err);
  console.error(`DEV32_BROWSER_FAIL: ${currentStepTag}: ${msg}`);
  process.exit(1);
});
