#!/usr/bin/env node
/**
 * DEV-34 Combined Functional Rule Editors, Dry-Run Preview & Version Lifecycle
 * Browser E2E (`dev34_browser.mjs`).
 *
 * Pure Node 22.14.0 ESM (zero npm dependencies).
 * Exercises all 10 DEV-34 scenarios (`C01`–`C10`) and all 6 features
 * (`FC-UX-SIMPLE-EDIT`, `FC-UX-ADVANCED-EDIT`, `FC-MOD-RULE`, `FC-MOD-PREVIEW`,
 * `FC-MOD-PUBLISH`, `FC-MOD-ROLLBACK`) against real `--release genezis-core` +
 * isolated TLS PostgreSQL across a real `SIGTERM` Core restart onto a fresh
 * loopback port, capturing 10 distinct validated clean PNG screenshots.
 */

import crypto from 'node:crypto';
import fs from 'node:fs';
import net from 'node:net';
import path from 'node:path';
import process from 'node:process';
import { spawn } from 'node:child_process';

const PNG_MAGIC = Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]);
const REQUIRED_SCREENSHOTS = [
  '01_rules_workspace.png',
  '02_simple_rule_editor.png',
  '03_advanced_lossless_roundtrip.png',
  '04_preview_dry_run.png',
  '05_published_stepup.png',
  '06_rollback_and_disable.png',
  '07_post_restart_history.png',
  '08_mobile_320px.png',
  '09_desktop_rules.png',
  '10_english_rules.png',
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
    process.env.DEV34_CHROME_BIN,
    process.env.DEV33_CHROME_BIN,
    process.env.DEV32_CHROME_BIN,
    process.env.DEV31_CHROME_BIN,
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
      testids: [...document.querySelectorAll('[data-testid]')].slice(0, 60).map((e) => e.getAttribute('data-testid')),
      textSample: (document.body.innerText || '').slice(0, 320),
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

  async setCheckbox(selector, desiredChecked, timeoutMs = 15_000) {
    await this.waitForCondition(
      `(() => { const el = document.querySelector(${JSON.stringify(selector)}); return Boolean(el && !el.disabled); })()`,
      `checkbox(${selector})`,
      timeoutMs,
    );
    await this.evalJs(`(() => {
      const el = document.querySelector(${JSON.stringify(selector)});
      if (!el) throw new Error('missing ' + ${JSON.stringify(selector)});
      el.scrollIntoView({ block: 'center', inline: 'nearest' });
      if (Boolean(el.checked) !== ${desiredChecked ? 'true' : 'false'}) {
        el.click();
      }
    })()`);
    await sleep(100);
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

  async waitRulesSettled() {
    await this.waitForCondition(
      `!document.querySelector('[data-testid="rules-loading-state"]') && Boolean(document.querySelector('[data-testid="rules-view"]')) && Boolean(document.querySelector('[data-testid="rule-preview-panel"]'))`,
      'rules view settled',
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
        ['DEV33', 'TEST:'].join('_') + '|' +
        ['DEV34', 'TEST:'].join('_') + '|' +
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
    console.log(`DEV34_SCREENSHOT ${filename} bytes=${buf.length} dims=${width}x${height} sha256=${sha256}`);
    return sha256;
  }

  async close() {
    for (const u of this.unsubs) u();
    this.unsubs = [];
    await this.browser.send('Target.closeTarget', { targetId: this.targetId }).catch(() => {});
    await this.browser.send('Target.disposeBrowserContext', { browserContextId: this.browserContextId }).catch(() => {});
  }
}

// ============================================================================
// Phase 1: Core Instance #1 (C01..C06 + PNGs 01..06)
// ============================================================================

async function runPhase1(browser, opts) {
  console.log(`DEV34_BROWSER_VERSIONS node=${process.version} chrome=${browser.browserVersion}`);
  const alphaScope = { kind: 'TENANT', tenant_id: 'proj-alpha' };
  const alphaPrimaryScope = { kind: 'TENANT', tenant_id: 'proj-alpha', resource_id: 'res-alpha-1' };
  const capturedHashes = {};
  const customRuleId = 'rule-alpha-custom-1';
  const disableRuleId = 'rule-alpha-spam-disable';

  const advancedRuleSpec = {
    ruleId: customRuleId,
    tenantId: 'proj-alpha',
    resourceId: 'res-alpha-1',
    version: 2,
    enabled: true,
    trigger: 'MESSAGE',
    predicate: {
      op: 'all',
      args: [
        { op: 'regex', field: 'event.text', value: '^Check.*http://.*' },
        { op: 'eq', field: 'subject.isNewcomer', value: true },
      ],
    },
    actions: [{ type: 'warn' }],
    limitsVersion: 2,
    priority: 75,
  };

  // C01: Launch/CSP + Rules Workspace + RBAC (member=403, applicant=404||403, foreign=404, mod=200 read/preview & 403 draft/publish) + DEV-25 preflight 409
  setStep('C01_RULES_WORKSPACE');
  const htmlRes = await httpJson(`${opts.baseUrl}/app/`, { method: 'GET' });
  assert(htmlRes.status === 200, `C01_HTML expected 200, got ${htmlRes.status}`);
  const csp = htmlRes.headers.get('content-security-policy') || '';
  assert(csp.includes("default-src 'self'") && !csp.includes('unsafe-eval'), 'C01_CSP invalid');
  const spaRes = await httpJson(`${opts.baseUrl}/app/rules`, { method: 'GET' });
  assert(spaRes.status === 200 && (spaRes.headers.get('content-type') || '').includes('text/html'), 'C01_SPA /app/rules');
  const vendorRes = await httpJson(`${opts.baseUrl}/app/vendor/telegram-web-app.js`, { method: 'GET' });
  assert(vendorRes.status === 200 && (vendorRes.headers.get('cache-control') || '').includes('immutable'), 'C01_VENDOR');

  const memberDenyPage = await browser.newIsolatedPage(opts.baseUrl, opts.screenshotDir, { width: 390, height: 844 }, capturedHashes);
  try {
    await memberDenyPage.loginSyntheticApi('member');
    const mr = await memberDenyPage.browserContractCall(
      'CR-09.rule.projection.v1',
      { request_id: randId('req'), scope: alphaScope, input: { resource_id: 'res-alpha-1' } },
      { includeCsrf: false, expectError: true },
    );
    assert(mr.status === 403, `C01_MEMBER_DENY expected 403, got ${mr.status}`);
  } finally {
    await memberDenyPage.close();
  }

  const applicantDenyPage = await browser.newIsolatedPage(opts.baseUrl, opts.screenshotDir, { width: 390, height: 844 }, capturedHashes);
  try {
    await applicantDenyPage.loginSyntheticApi('applicant');
    const ar = await applicantDenyPage.browserContractCall(
      'CR-09.rule.projection.v1',
      { request_id: randId('req'), scope: alphaScope, input: { resource_id: 'res-alpha-1' } },
      { includeCsrf: false, expectError: true },
    );
    assert(
      ar.status === 404 || ar.status === 403,
      `C01_APPLICANT_DENY expected 404 or 403, got ${ar.status}`,
    );
  } finally {
    await applicantDenyPage.close();
  }

  const foreignPage = await browser.newIsolatedPage(opts.baseUrl, opts.screenshotDir, { width: 390, height: 844 }, capturedHashes);
  try {
    await foreignPage.loginSyntheticApi('foreign_owner');
    const fr = await foreignPage.browserContractCall(
      'CR-09.rule.projection.v1',
      { request_id: randId('req'), scope: alphaScope, input: { resource_id: 'res-alpha-1' } },
      { includeCsrf: false, expectError: true },
    );
    assert(fr.status === 404, `C01_FOREIGN_DENY expected 404, got ${fr.status}`);
  } finally {
    await foreignPage.close();
  }

  const modRbacPage = await browser.newIsolatedPage(opts.baseUrl, opts.screenshotDir, { width: 390, height: 844 }, capturedHashes);
  try {
    await modRbacPage.loginSyntheticApi('moderator');
    const modProj = await modRbacPage.browserContractCall(
      'CR-09.rule.projection.v1',
      { request_id: randId('req'), scope: alphaScope, input: { resource_id: 'res-alpha-1' } },
      { includeCsrf: false },
    );
    assert(modProj.status === 200, `C01_MOD_PROJ expected 200, got ${modProj.status}`);
    const modPrev = await modRbacPage.browserContractCall(
      'CR-09.rule.preview.v1',
      {
        request_id: randId('req'),
        scope: alphaPrimaryScope,
        input: { rule_id: 'rule-alpha-links-v1', rule_version: 2, sample_event_ids: ['sample-msg-promo-link'] },
      },
      { includeCsrf: false },
    );
    assert(
      modPrev.status === 200 && modPrev.json?.result?.evaluation === 'MATCH',
      `C01_MOD_PREVIEW expected 200 MATCH, got ${modPrev.status} ${JSON.stringify(modPrev.json)}`,
    );
    const modDraftDeny = await modRbacPage.browserContractCall(
      'CR-09.rule.draft.save.v1',
      {
        request_id: randId('req'),
        scope: alphaPrimaryScope,
        input: {
          rule_id: 'rule-mod-denied',
          rule_version: 1,
          write_mode: 'CREATE',
          rule: { ...advancedRuleSpec, ruleId: 'rule-mod-denied', version: 1 },
        },
        idempotency_key: randId('idem'),
        expected_version: 1,
      },
      { expectError: true },
    );
    assert(modDraftDeny.status === 403, `C01_MOD_DRAFT_DENY expected 403, got ${modDraftDeny.status}`);
    const modPubDeny = await modRbacPage.browserContractCall(
      'CR-09.rule.publish.v1',
      {
        request_id: randId('req'),
        scope: alphaPrimaryScope,
        input: { rule_id: 'rule-alpha-links-v1', rule_version: 2 },
        idempotency_key: randId('idem'),
        expected_version: 2,
      },
      { expectError: true },
    );
    assert(modPubDeny.status === 403, `C01_MOD_PUBLISH_DENY expected 403, got ${modPubDeny.status}`);
  } finally {
    await modRbacPage.close();
  }

  const ownerPage = await browser.newIsolatedPage(opts.baseUrl, opts.screenshotDir, { width: 390, height: 844 }, capturedHashes);
  try {
    await ownerPage.loginPersona('owner', 'home-owner');

    // Verify DEV-25 empty-input CR-09.rule.publish.v1 preflight fallback still returns 409 INVALID_STATE
    const preflightRes = await ownerPage.browserContractCall(
      'CR-09.rule.publish.v1',
      { request_id: randId('req-preflight'), scope: alphaScope, input: {} },
      { expectError: true },
    );
    assert(
      preflightRes.status === 409 && preflightRes.json?.code === 'INVALID_STATE',
      `C01_DEV25_PREFLIGHT expected 409 INVALID_STATE, got ${preflightRes.status} ${JSON.stringify(preflightRes.json)}`,
    );

    await ownerPage.clickWhenEnabled('[data-testid="nav-rules"]');
    await ownerPage.waitRulesSettled();
    await ownerPage.waitForSelector('[data-testid="rule-simple-editor-panel"]');

    const listRes = await ownerPage.browserContractCall(
      'CR-09.rule.list.v1',
      { request_id: randId('req'), scope: alphaScope, input: { page: { limit: 50 } } },
      { includeCsrf: false },
    );
    const listItems = listRes.json?.result?.items || [];
    assert(
      listRes.status === 200
        && Array.isArray(listItems)
        && listItems.length >= 2
        && listItems.some((i) => i.rule_id === 'rule-alpha-links-v1')
        && listItems.some((i) => i.rule_id === disableRuleId),
      `C01_LIST invalid: status=${listRes.status} items=${JSON.stringify(listItems)}`,
    );

    await ownerPage.scrollBelowHeader('[data-testid="rules-view"]', { extraGap: 8 });
    await ownerPage.captureScreenshot('01_rules_workspace.png', 320, 320);
    console.log('DEV34_CRITERION_01=PASS');

    // C02: Simple Rule Editor (`rule-alpha-custom-1` v1 DRAFT) + CAS 409 + invalid regex 400
    setStep('C02_SIMPLE_RULE_EDITOR');
    await ownerPage.selectOptionWhenPresent('[data-testid="rules-select"]', '__new__');
    await ownerPage.fillTextField('[data-testid="simple-rule-id-input"]', customRuleId);
    await ownerPage.fillTextField('[data-testid="simple-priority-input"]', '75');
    await ownerPage.selectOptionWhenPresent('[data-testid="simple-predicate-op-select"]', 'contains');
    await ownerPage.selectOptionWhenPresent('[data-testid="simple-predicate-field-select"]', 'event.text');
    await ownerPage.fillTextField('[data-testid="simple-predicate-value-input"]', 'promo.invalid');
    await ownerPage.selectOptionWhenPresent('[data-testid="simple-action-type-select"]', 'warn');
    await ownerPage.clickWhenEnabled('[data-testid="rule-draft-save-btn"]');
    await ownerPage.waitForSelector('[data-testid="rules-feedback"]', 15_000);
    await ownerPage.waitForSelector(`[data-testid="rule-history-row-${customRuleId}-v1"]`, 15_000);

    // CAS conflict -> 409 on wrong expected_version=99
    const casConflict = await ownerPage.browserContractCall(
      'CR-09.rule.draft.save.v1',
      {
        request_id: randId('req'),
        scope: alphaPrimaryScope,
        input: {
          rule_id: customRuleId,
          rule_version: 2,
          write_mode: 'UPDATE',
          rule: {
            ruleId: customRuleId,
            tenantId: 'proj-alpha',
            resourceId: 'res-alpha-1',
            version: 2,
            enabled: true,
            trigger: 'MESSAGE',
            predicate: { op: 'contains', field: 'event.text', value: 'promo.invalid' },
            actions: [{ type: 'warn' }],
            limitsVersion: 2,
            priority: 75,
          },
        },
        idempotency_key: randId('idem'),
        expected_version: 99,
      },
      { expectError: true },
    );
    assert(casConflict.status === 409, `C02_CAS_CONFLICT expected 409, got ${casConflict.status}`);

    // Bad regexes `(abc` and `a{1,5}` -> 400
    for (const badPattern of ['(abc', 'a{1,5}']) {
      const badRe = await ownerPage.browserContractCall(
        'CR-09.rule.draft.save.v1',
        {
          request_id: randId('req'),
          scope: alphaPrimaryScope,
          input: {
            rule_id: customRuleId,
            rule_version: 2,
            write_mode: 'UPDATE',
            rule: {
              ruleId: customRuleId,
              tenantId: 'proj-alpha',
              resourceId: 'res-alpha-1',
              version: 2,
              enabled: true,
              trigger: 'MESSAGE',
              predicate: { op: 'regex', field: 'event.text', value: badPattern },
              actions: [{ type: 'warn' }],
              limitsVersion: 2,
              priority: 75,
            },
          },
          idempotency_key: randId('idem'),
          expected_version: 1,
        },
        { expectError: true },
      );
      assert(badRe.status === 400, `C02_BAD_REGEX(${badPattern}) expected 400, got ${badRe.status}`);
    }

    await ownerPage.scrollBelowHeader('[data-testid="rule-simple-editor-panel"]', { extraGap: 10 });
    await ownerPage.captureScreenshot('02_simple_rule_editor.png', 320, 320);
    console.log('DEV34_CRITERION_02=PASS');

    // C03: Advanced JSON Lossless Roundtrip (`SIMPLE -> ADVANCED -> SIMPLE -> ADVANCED`, save v2 DRAFT)
    setStep('C03_ADVANCED_LOSSLESS_ROUNDTRIP');
    await ownerPage.clickWhenEnabled('[data-testid="editor-mode-advanced-btn"]');
    await ownerPage.waitForSelector('[data-testid="rule-advanced-editor-panel"]');
    await ownerPage.fillTextField(
      '[data-testid="advanced-json-textarea"]',
      JSON.stringify(advancedRuleSpec, null, 2),
    );
    await ownerPage.clickWhenEnabled('[data-testid="advanced-apply-json-btn"]');
    await ownerPage.waitForSelector('[data-testid="rules-feedback"]', 15_000);

    // Switch ADVANCED -> SIMPLE and confirm complex predicate preserved banner
    await ownerPage.clickWhenEnabled('[data-testid="editor-mode-simple-btn"]');
    await ownerPage.waitForSelector('[data-testid="simple-complex-preserved-banner"]', 12_000);

    // Switch back SIMPLE -> ADVANCED and verify nested `all` + `regex` + `isNewcomer` survived losslessly
    await ownerPage.clickWhenEnabled('[data-testid="editor-mode-advanced-btn"]');
    await ownerPage.waitForSelector('[data-testid="advanced-json-textarea"]', 12_000);
    const roundtripText = await ownerPage.evalJs(
      `document.querySelector('[data-testid="advanced-json-textarea"]')?.value || ''`,
    );
    const roundtripSpec = JSON.parse(roundtripText);
    assert(
      roundtripSpec.predicate?.op === 'all'
        && Array.isArray(roundtripSpec.predicate?.args)
        && roundtripSpec.predicate.args.length === 2
        && roundtripSpec.predicate.args[0]?.op === 'regex'
        && roundtripSpec.predicate.args[0]?.value === '^Check.*http://.*'
        && roundtripSpec.predicate.args[1]?.op === 'eq'
        && roundtripSpec.predicate.args[1]?.field === 'subject.isNewcomer'
        && roundtripSpec.predicate.args[1]?.value === true,
      `C03_LOSSLESS_MISMATCH: ${roundtripText}`,
    );

    await ownerPage.clickWhenEnabled('[data-testid="rule-draft-save-btn"]');
    await ownerPage.waitForSelector(`[data-testid="rule-history-row-${customRuleId}-v2"]`, 15_000);
    await ownerPage.scrollBelowHeader('[data-testid="rule-advanced-editor-panel"]', { extraGap: 10 });
    await ownerPage.captureScreenshot('03_advanced_lossless_roundtrip.png', 320, 320);
    console.log('DEV34_CRITERION_03=PASS');

    // C04: Dry-Run Preview (`MATCH`, `NO_MATCH`, `NOT_EVALUATED`, 0 durable quota & 0 effects emitted)
    setStep('C04_PREVIEW_DRY_RUN');
    await ownerPage.setCheckbox('[data-testid="preview-sample-checkbox-sample-msg-promo-link"]', true);
    await ownerPage.setCheckbox('[data-testid="preview-sample-checkbox-sample-msg-clean-chat"]', false);
    await ownerPage.setCheckbox('[data-testid="preview-sample-checkbox-sample-join-bot"]', false);
    await ownerPage.setCheckbox('[data-testid="preview-sample-checkbox-sample-fact-spam"]', false);
    await ownerPage.clickWhenEnabled('[data-testid="rule-preview-run-btn"]');
    await ownerPage.waitForCondition(
      `(() => {
        const badge = document.querySelector('[data-testid="preview-result-badge"]')?.textContent || '';
        const cnt = document.querySelector('[data-testid="preview-side-effect-counters"]')?.textContent || '';
        const nums = cnt.match(/\\d+/g) || [];
        return /MATCH|Сработало|Matched/i.test(badge) && nums.length >= 2 && nums[0] === '0' && nums[1] === '0';
      })()`,
      'preview MATCH and 0/0 side-effect counters rendered',
      15_000,
    );

    const noMatchRes = await ownerPage.browserContractCall(
      'CR-09.rule.preview.v1',
      {
        request_id: randId('req'),
        scope: alphaPrimaryScope,
        input: { rule_id: customRuleId, rule_version: 2, sample_event_ids: ['sample-msg-clean-chat'] },
      },
      { includeCsrf: false },
    );
    assert(
      noMatchRes.status === 200 && noMatchRes.json?.result?.evaluation === 'NO_MATCH',
      `C04_NO_MATCH expected 200 NO_MATCH, got ${noMatchRes.status} ${JSON.stringify(noMatchRes.json)}`,
    );

    const emptyRes = await ownerPage.browserContractCall(
      'CR-09.rule.preview.v1',
      {
        request_id: randId('req'),
        scope: alphaPrimaryScope,
        input: { rule_id: customRuleId, rule_version: 2, sample_event_ids: [] },
      },
      { includeCsrf: false },
    );
    assert(
      emptyRes.status === 200 && emptyRes.json?.result?.evaluation === 'NOT_EVALUATED',
      `C04_EMPTY_PREVIEW expected 200 NOT_EVALUATED, got ${emptyRes.status} ${JSON.stringify(emptyRes.json)}`,
    );

    const projC04 = await ownerPage.browserContractCall(
      'CR-09.rule.projection.v1',
      { request_id: randId('req'), scope: alphaScope, input: { resource_id: 'res-alpha-1' } },
      { includeCsrf: false },
    );
    assert(
      projC04.status === 200
        && projC04.json?.result?.durable_quota_used === 0
        && projC04.json?.result?.effects_emitted_count === 0,
      `C04_ZERO_SIDE_EFFECTS mismatch: ${JSON.stringify(projC04.json?.result)}`,
    );

    await ownerPage.scrollBelowHeader('[data-testid="rule-preview-panel"]', { extraGap: 10 });
    await ownerPage.captureScreenshot('04_preview_dry_run.png', 320, 320);
    console.log('DEV34_CRITERION_04=PASS');

    // C05: Step-Up Guarded Publish (missing Step-Up -> 403, publish v3, v4 DRAFT, Step-Up replay -> 409, publish v5)
    setStep('C05_PUBLISHED_STEPUP');
    const missingSu = await ownerPage.browserContractCall(
      'CR-09.rule.publish.v1',
      {
        request_id: randId('req'),
        scope: alphaPrimaryScope,
        input: { rule_id: customRuleId, rule_version: 2 },
        idempotency_key: randId('idem'),
        expected_version: 2,
      },
      { expectError: true },
    );
    assert(missingSu.status === 403, `C05_MISSING_STEPUP expected 403, got ${missingSu.status}`);

    await ownerPage.selectOptionWhenPresent('[data-testid="rule-stepup-intent-select"]', 'CR-09.rule.publish.v1');
    await ownerPage.clickWhenEnabled('[data-testid="rule-stepup-proof-btn"]');
    await ownerPage.waitForCondition(
      `(document.querySelector('[data-testid="rule-stepup-proof-input"]')?.value || '').trim().length > 0`,
      'step-up proof minted for v3 publish',
      15_000,
    );
    const consumedProofId = await ownerPage.evalJs(
      `(document.querySelector('[data-testid="rule-stepup-proof-input"]')?.value || '').trim()`,
    );
    assert(consumedProofId.length > 0, 'C05_CONSUMED_PROOF empty');

    await ownerPage.clickWhenEnabled('[data-testid="rule-publish-btn"]');
    await ownerPage.waitForSelector(`[data-testid="rule-history-row-${customRuleId}-v3"]`, 15_000);

    // Save v4 DRAFT (priority: 85, preserving complex AST) via API
    const v4Save = await ownerPage.browserContractCall('CR-09.rule.draft.save.v1', {
      request_id: randId('req'),
      scope: alphaPrimaryScope,
      input: {
        rule_id: customRuleId,
        rule_version: 4,
        write_mode: 'UPDATE',
        rule: { ...advancedRuleSpec, version: 4, priority: 85 },
      },
      idempotency_key: randId('idem'),
      expected_version: 3,
    });
    assert(
      v4Save.status === 200 && v4Save.json?.result?.version === 4 && v4Save.json?.result?.state === 'DRAFT',
      `C05_V4_DRAFT failed: ${v4Save.status} ${JSON.stringify(v4Save.json)}`,
    );

    // Replay already-consumed Step-Up proof against valid v4 DRAFT -> must fail closed 409 INVALID_STATE
    const suReplay = await ownerPage.browserContractCall(
      'CR-09.rule.publish.v1',
      {
        request_id: randId('req'),
        scope: alphaPrimaryScope,
        input: { rule_id: customRuleId, rule_version: 4 },
        idempotency_key: randId('idem-replay'),
        expected_version: 4,
        security_references: { proof_id: consumedProofId },
      },
      { expectError: true },
    );
    assert(
      suReplay.status === 409,
      `C05_STEPUP_REPLAY expected 409, got ${suReplay.status} ${JSON.stringify(suReplay.json)}`,
    );

    // Refresh workspace and publish v5 PUBLISHED via UI with a fresh Step-Up proof
    await ownerPage.clickWhenEnabled('[data-testid="rules-refresh-btn"]');
    await ownerPage.waitRulesSettled();
    await ownerPage.waitForSelector(`[data-testid="rule-history-row-${customRuleId}-v4"]`, 15_000);
    await ownerPage.selectOptionWhenPresent('[data-testid="rule-stepup-intent-select"]', 'CR-09.rule.publish.v1');
    await ownerPage.clickWhenEnabled('[data-testid="rule-stepup-proof-btn"]');
    await ownerPage.waitForCondition(
      `(document.querySelector('[data-testid="rule-stepup-proof-input"]')?.value || '').trim().length > 0`,
      'step-up proof minted for v5 publish',
      15_000,
    );
    await ownerPage.clickWhenEnabled('[data-testid="rule-publish-btn"]');
    await ownerPage.waitForSelector(`[data-testid="rule-history-row-${customRuleId}-v5"]`, 15_000);
    await ownerPage.scrollBelowHeader(`[data-testid="rule-history-row-${customRuleId}-v5"]`, { extraGap: 12 });
    await ownerPage.captureScreenshot('05_published_stepup.png', 320, 320);
    console.log('DEV34_CRITERION_05=PASS');

    // C06: Monotonic Forward Rollback (v3 -> v6 PUBLISHED) + Disable (`rule-alpha-spam-disable` -> v3 DISABLED)
    setStep('C06_ROLLBACK_AND_DISABLE');
    await ownerPage.selectOptionWhenPresent('[data-testid="rule-stepup-intent-select"]', 'CR-09.rule.rollback.v1');
    await ownerPage.clickWhenEnabled('[data-testid="rule-stepup-proof-btn"]');
    await ownerPage.waitForCondition(
      `(document.querySelector('[data-testid="rule-stepup-proof-input"]')?.value || '').trim().length > 0`,
      'step-up proof minted for rollback',
      15_000,
    );
    await ownerPage.clickWhenEnabled(`[data-testid="rule-rollback-btn-${customRuleId}-v3"]`);
    await ownerPage.waitForSelector(`[data-testid="rule-history-row-${customRuleId}-v6"]`, 15_000);

    const projAfterRb = await ownerPage.browserContractCall(
      'CR-09.rule.projection.v1',
      { request_id: randId('req'), scope: alphaScope, input: { resource_id: 'res-alpha-1' } },
      { includeCsrf: false },
    );
    const customAfterRb = (projAfterRb.json?.result?.rules || []).find((r) => r.rule_id === customRuleId);
    const v6Snap = (customAfterRb?.versions || []).find((v) => v.version === 6);
    assert(
      Boolean(
        customAfterRb
          && customAfterRb.current_version === 6
          && customAfterRb.latest_state === 'PUBLISHED'
          && customAfterRb.versions.length === 6
          && v6Snap?.rolled_back_from_version === 3
          && v6Snap?.spec?.priority === 75
          && v6Snap?.spec?.predicate?.op === 'all',
      ),
      `C06_ROLLBACK_VERIFY mismatch: ${JSON.stringify(customAfterRb)}`,
    );

    // Switch to `rule-alpha-spam-disable` and disable via Step-Up
    await ownerPage.selectOptionWhenPresent('[data-testid="rules-select"]', disableRuleId);
    await ownerPage.waitForSelector(`[data-testid="rule-history-row-${disableRuleId}-v2"]`, 15_000);
    await ownerPage.selectOptionWhenPresent('[data-testid="rule-stepup-intent-select"]', 'CR-09.rule.disable.v1');
    await ownerPage.clickWhenEnabled('[data-testid="rule-stepup-proof-btn"]');
    await ownerPage.waitForCondition(
      `(document.querySelector('[data-testid="rule-stepup-proof-input"]')?.value || '').trim().length > 0`,
      'step-up proof minted for disable',
      15_000,
    );
    await ownerPage.clickWhenEnabled('[data-testid="rule-disable-btn"]');
    await ownerPage.waitForSelector(`[data-testid="rule-history-row-${disableRuleId}-v3"]`, 15_000);
    await ownerPage.waitForCondition(
      `/DISABLED|Отключено/i.test(document.querySelector('[data-testid="rule-history-row-${disableRuleId}-v3"]')?.textContent || '')`,
      'rule-alpha-spam-disable v3 DISABLED rendered',
      15_000,
    );

    await ownerPage.scrollBelowHeader(`[data-testid="rule-history-row-${disableRuleId}-v3"]`, { extraGap: 12 });
    await ownerPage.captureScreenshot('06_rollback_and_disable.png', 320, 320);
    await ownerPage.assertCleanRuntime('C01_06_OWNER');
    await ownerPage.assertNoSecretLeaks('C01_06_OWNER');
    console.log('DEV34_CRITERION_06=PASS');
  } finally {
    await ownerPage.close();
  }

  fs.mkdirSync(path.dirname(opts.stateFile), { recursive: true });
  fs.writeFileSync(
    opts.stateFile,
    JSON.stringify({ customRuleId, disableRuleId, capturedHashes }),
    { mode: 0o600 },
  );
}

// ============================================================================
// Phase 2: Core Instance #2 on Fresh Port After SIGTERM Restart (C07..C10 + PNGs 07..10)
// ============================================================================

async function runPhase2(browser, opts) {
  setStep('C07_POST_RESTART_HISTORY');
  assert(fs.existsSync(opts.stateFile), 'Phase 2 requires state file from Phase 1');
  const persisted = JSON.parse(fs.readFileSync(opts.stateFile, 'utf8'));
  const alphaScope = { kind: 'TENANT', tenant_id: 'proj-alpha' };
  const customRuleId = persisted.customRuleId || 'rule-alpha-custom-1';
  const disableRuleId = persisted.disableRuleId || 'rule-alpha-spam-disable';
  const capturedHashes = { ...(persisted.capturedHashes || {}) };

  const ownerPage = await browser.newIsolatedPage(opts.baseUrl, opts.screenshotDir, { width: 390, height: 844 }, capturedHashes);
  try {
    await ownerPage.loginPersona('owner', 'home-owner');
    await ownerPage.clickWhenEnabled('[data-testid="nav-rules"]');
    await ownerPage.waitRulesSettled();

    // Verify durable PostgreSQL state across restart via projection API
    const projPost = await ownerPage.browserContractCall(
      'CR-09.rule.projection.v1',
      { request_id: randId('req'), scope: alphaScope, input: { resource_id: 'res-alpha-1' } },
      { includeCsrf: false },
    );
    const pRes = projPost.json?.result;
    const customPost = (pRes?.rules || []).find((r) => r.rule_id === customRuleId);
    const spamPost = (pRes?.rules || []).find((r) => r.rule_id === disableRuleId);
    const v6Post = (customPost?.versions || []).find((v) => v.version === 6);
    assert(
      projPost.status === 200
        && pRes?.durable_quota_used === 0
        && pRes?.effects_emitted_count === 0
        && Array.isArray(pRes?.audit_log)
        && pRes.audit_log.length >= 5
        && customPost?.current_version === 6
        && customPost?.latest_state === 'PUBLISHED'
        && v6Post?.rolled_back_from_version === 3
        && v6Post?.spec?.predicate?.op === 'all'
        && spamPost?.latest_state === 'DISABLED',
      `C07_POST_RESTART mismatch: ${JSON.stringify({ customPost, spamPost, q: pRes?.durable_quota_used, e: pRes?.effects_emitted_count })}`,
    );

    await ownerPage.selectOptionWhenPresent('[data-testid="rules-select"]', customRuleId);
    await ownerPage.waitForSelector(`[data-testid="rule-history-row-${customRuleId}-v6"]`, 15_000);
    await ownerPage.waitForSelector('[data-testid="simple-complex-preserved-banner"]', 12_000);
    await ownerPage.waitForSelector('[data-testid="rules-audit-log"]', 12_000);
    await ownerPage.scrollBelowHeader(`[data-testid="rule-history-row-${customRuleId}-v6"]`, { extraGap: 12 });
    await ownerPage.captureScreenshot('07_post_restart_history.png', 320, 320);
    console.log('DEV34_CRITERION_07=PASS');

    // C08: Exact 320x640 Mobile Layout, Zero Horizontal Overflow & >= 44px Touch Targets
    setStep('C08_MOBILE_320PX');
    await ownerPage.setViewport(320, 640);
    await sleep(160);
    await ownerPage.assertNoHorizontalOverflow('C08_320PX', true);
    await ownerPage.evalJs(`window.scrollTo(0, 0)`);
    await sleep(120);
    await ownerPage.captureScreenshot('08_mobile_320px.png', 320, 320, 320);
    console.log('DEV34_CRITERION_08=PASS');

    // C09: Desktop 1280x800 Layout + Keyboard Tab Focus + Offline Banner Recovery
    setStep('C09_DESKTOP_TAB_OFFLINE');
    await ownerPage.setViewport(1280, 800);
    await sleep(160);
    await ownerPage.assertNoHorizontalOverflow('C09_DESKTOP', false);
    await ownerPage.evalJs(`document.body.focus()`);
    const focused = [];
    for (let i = 0; i < 6; i += 1) {
      await ownerPage.send('Input.dispatchKeyEvent', { type: 'keyDown', key: 'Tab', code: 'Tab', windowsVirtualKeyCode: 9 });
      await ownerPage.send('Input.dispatchKeyEvent', { type: 'keyUp', key: 'Tab', code: 'Tab', windowsVirtualKeyCode: 9 });
      const active = await ownerPage.evalJs(`document.activeElement?.getAttribute('data-testid') || document.activeElement?.tagName || ''`);
      if (active) focused.push(active);
    }
    assert(new Set(focused).size >= 2, `C09_TAB_FOCUS insufficient: ${JSON.stringify(focused)}`);
    await ownerPage.evalJs(`window.scrollTo(0, 0)`);
    await sleep(120);
    await ownerPage.captureScreenshot('09_desktop_rules.png', 1200, 600);

    ownerPage.allowExpectedNetworkErrors = true;
    try {
      await ownerPage.send('Network.emulateNetworkConditions', { offline: true, latency: 0, downloadThroughput: 0, uploadThroughput: 0 });
      await ownerPage.clickWhenEnabled('[data-testid="rules-refresh-btn"]');
      await ownerPage.waitForSelector('[data-testid="rules-offline-banner"]', 12_000);
    } finally {
      await ownerPage.send('Network.emulateNetworkConditions', { offline: false, latency: 0, downloadThroughput: -1, uploadThroughput: -1 });
      ownerPage.allowExpectedNetworkErrors = false;
    }
    await ownerPage.clickWhenEnabled('[data-testid="rules-refresh-btn"]');
    await ownerPage.waitRulesSettled();
    console.log('DEV34_CRITERION_09=PASS');

    // C10: Pure English Locale (0 Cyrillic in rules-view AND header/nav, 0 raw keys) + Matrix JSON
    setStep('C10_ENGLISH_AND_MATRIX');
    await ownerPage.setViewport(390, 844);
    await sleep(140);
    await ownerPage.clickWhenEnabled('[data-testid="lang-quick-toggle"]');
    await ownerPage.waitForCondition(
      `(() => {
        const b = document.querySelector('[data-testid="lang-quick-toggle"]');
        const viewTxt = document.querySelector('[data-testid="rules-view"]')?.innerText || '';
        const headerTxt = document.querySelector('header')?.innerText || '';
        return Boolean(b && !b.disabled && viewTxt.length > 40 && !/[А-Яа-яЁё]/.test(viewTxt) && !/[А-Яа-яЁё]/.test(headerTxt));
      })()`,
      'EN rules view & header settled with 0 Cyrillic',
      15_000,
    );
    const enView = await ownerPage.evalJs(`document.querySelector('[data-testid="rules-view"]')?.innerText || ''`);
    const enHeader = await ownerPage.evalJs(`document.querySelector('header')?.innerText || ''`);
    const enViewNoContracts = enView.replace(/CR-\d+\.[a-z0-9_.-]+\.v\d+/gi, '');
    assert(!/[А-Яа-яЁё]/.test(enView), 'C10_EN_CYRILLIC leaked in rules-view');
    assert(!/[А-Яа-яЁё]/.test(enHeader), 'C10_EN_CYRILLIC leaked in header/nav');
    assert(!/\b(rules|ruleEditor|i18n)\.[a-z]+\.[a-z]+/i.test(enViewNoContracts), 'C10_EN_RAW_KEY leaked in rules-view');
    await ownerPage.evalJs(`window.scrollTo(0, 0)`);
    await sleep(120);
    await ownerPage.captureScreenshot('10_english_rules.png', 320, 320);

    await ownerPage.assertCleanRuntime('C07_10_OWNER');
    await ownerPage.assertNoSecretLeaks('C07_10_OWNER');
  } finally {
    await ownerPage.close();
  }

  for (const name of REQUIRED_SCREENSHOTS) {
    assert(Boolean(capturedHashes[name]), `C10_PNG_MISSING ${name}`);
    assert(fs.existsSync(path.join(opts.screenshotDir, name)), `C10_PNG_DISK ${name}`);
  }
  assert(new Set(Object.values(capturedHashes)).size === 10, 'C10_PNG_DISTINCT expected 10 distinct SHA-256 hashes');

  const matrixPayload = {
    features: {
      'FC-UX-SIMPLE-EDIT': 'PASS',
      'FC-UX-ADVANCED-EDIT': 'PASS',
      'FC-MOD-RULE': 'PASS',
      'FC-MOD-PREVIEW': 'PASS',
      'FC-MOD-PUBLISH': 'PASS',
      'FC-MOD-ROLLBACK': 'PASS',
    },
    lossless_roundtrip_verified: true,
    preview_side_effect_free: true,
    rollback_history_verified: true,
    restart_persisted: true,
    scenarios_count: 10,
    matrix: {
      c01_rules_workspace_rbac_and_dev25_preflight: 'PASS',
      c02_simple_editor_draft_save_cas_409_bad_regex_400: 'PASS',
      c03_advanced_json_lossless_roundtrip_and_v2_draft: 'PASS',
      c04_dry_run_preview_zero_side_effects: 'PASS',
      c05_stepup_publish_replay_409_and_multi_version: 'PASS',
      c06_monotonic_rollback_v6_and_disable_rule: 'PASS',
      c07_post_restart_pg_durability_and_history: 'PASS',
      c08_mobile_320px_zero_overflow_touch_targets: 'PASS',
      c09_desktop_1280px_tab_focus_and_offline_banner: 'PASS',
      c10_english_locale_clean_runtime_and_10_pngs: 'PASS',
    },
  };
  console.log(`DEV34_RULES_MATRIX_JSON=${JSON.stringify(matrixPayload)}`);
  console.log('DEV34_CRITERION_10=PASS');
  console.log('TELEGRAM_LIVE_GUI_NOT_RUN=true');
}

async function main() {
  const opts = parseArgs(process.argv);
  const _adapterToken = readAdapterToken(opts.adapterSecretFile);
  const chromePath = findChromeBinary(opts.chromeBin);
  const debugPort = await allocateLoopbackPort();
  const userDataDir = path.join(
    path.dirname(opts.stateFile),
    `chrome-profile-dev34-p${opts.phase}-${crypto.randomBytes(4).toString('hex')}`,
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
  console.error(`DEV34_BROWSER_FAIL: ${currentStepTag}: ${msg}`);
  process.exit(1);
});
