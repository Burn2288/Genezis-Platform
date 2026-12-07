#!/usr/bin/env node
/**
 * DEV-31 Combined Functional Spaces & Access Grants Browser E2E (`dev31_browser.mjs`).
 *
 * Pure Node 22.14.0 ESM (zero npm dependencies).
 * Exercises all 10 DEV-31 scenarios (`C01`–`C10`) and 5 features (`FC-SPACE-STARTER`,
 * `FC-SPACE-INTEREST`, `FC-SPACE-REQUEST`, `FC-SPACE-GRANT`, `FC-SPACE-RESOURCE-GUARD`)
 * against real `--release genezis-core` + isolated TLS PostgreSQL across a real `SIGTERM`
 * Core restart onto a fresh loopback port, capturing 10 distinct validated clean PNGs.
 */

import crypto from 'node:crypto';
import fs from 'node:fs';
import net from 'node:net';
import path from 'node:path';
import process from 'node:process';
import { spawn } from 'node:child_process';

const PNG_MAGIC = Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]);
const REQUIRED_SCREENSHOTS = [
  '01_spaces_catalog.png',
  '02_starter_policy_publish.png',
  '03_interests_and_topic_nav.png',
  '04_additional_space_request.png',
  '05_grant_issued.png',
  '06_grant_revoked_expired.png',
  '07_onboarding_grant_status.png',
  '08_mobile_320px.png',
  '09_desktop_spaces.png',
  '10_english_spaces.png',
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
    process.env.DEV31_CHROME_BIN,
    process.env.DEV30_CHROME_BIN,
    process.env.DEV29_CHROME_BIN,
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

  async waitSpacesSettled() {
    await this.waitForCondition(
      `!document.querySelector('[data-testid="spaces-loading-state"]') && Boolean(document.querySelector('[data-testid="spaces-view"]')) && Boolean(document.querySelector('[data-testid="spaces-catalog-grid"]'))`,
      'spaces settled',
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

  async captureScreenshot(filename, minW = 320, minH = 320) {
    await this.evalJs(`new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)))`);
    await sleep(100);
    const shot = await this.send('Page.captureScreenshot', { format: 'png', fromSurface: true });
    assert(typeof shot.data === 'string' && shot.data.length > 0, `captureScreenshot(${filename}) empty`);
    const buf = Buffer.from(shot.data, 'base64');
    const { width, height } = parsePngDims(buf, filename);
    assert(width >= minW && height >= minH, `${filename}: dims ${width}x${height} < ${minW}x${minH}`);
    const sha256 = crypto.createHash('sha256').update(buf).digest('hex');
    for (const [prevName, prevHash] of Object.entries(this.capturedHashes)) {
      assert(prevHash !== sha256, `duplicate screenshot SHA-256: ${filename} matches ${prevName}`);
    }
    this.capturedHashes[filename] = sha256;
    fs.mkdirSync(this.screenshotDir, { recursive: true });
    fs.writeFileSync(path.join(this.screenshotDir, filename), buf);
    console.log(`DEV31_SCREENSHOT ${filename} bytes=${buf.length} dims=${width}x${height} sha256=${sha256}`);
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

// ============================================================================
// Phase 1: Core Instance #1 (C01..C07 + PNGs 01..07)
// ============================================================================

async function runPhase1(browser, opts) {
  console.log(`DEV31_BROWSER_VERSIONS node=${process.version} chrome=${browser.browserVersion}`);
  const alphaScope = { kind: 'TENANT', tenant_id: 'proj-alpha' };
  const alphaPrimaryScope = { kind: 'TENANT', tenant_id: 'proj-alpha', resource_id: 'res-alpha-1' };
  const betaScope = { kind: 'TENANT', tenant_id: 'proj-beta' };
  const capturedHashes = {};

  let directAppGrantId = '';
  let directNewsGrantId = '';
  let additionalVipGrantId = '';
  let applicantSubId = '';

  // C01: Launch/CSP + Spaces Catalog, Filters, FORUM_TOPIC Navigation-Only & Tenant Isolation
  setStep('C01_SPACES_CATALOG');
  const htmlRes = await httpJson(`${opts.baseUrl}/app/`, { method: 'GET' });
  assert(htmlRes.status === 200, `C01_HTML expected 200, got ${htmlRes.status}`);
  const csp = htmlRes.headers.get('content-security-policy') || '';
  assert(csp.includes("default-src 'self'") && !csp.includes('unsafe-eval'), 'C01_CSP invalid');
  const spaRes = await httpJson(`${opts.baseUrl}/app/spaces`, { method: 'GET' });
  assert(spaRes.status === 200 && (spaRes.headers.get('content-type') || '').includes('text/html'), 'C01_SPA /app/spaces');
  const vendorRes = await httpJson(`${opts.baseUrl}/app/vendor/telegram-web-app.js`, { method: 'GET' });
  assert(vendorRes.status === 200 && (vendorRes.headers.get('cache-control') || '').includes('immutable'), 'C01_VENDOR');

  const ownerPage = await browser.newIsolatedPage(opts.baseUrl, opts.screenshotDir, { width: 390, height: 844 }, capturedHashes);
  try {
    await ownerPage.loginPersona('owner', 'home-owner');
    await ownerPage.clickWhenEnabled('[data-testid="nav-spaces"]');
    await ownerPage.waitSpacesSettled();

    const listAll = await ownerPage.browserContractCall(
      'CR-03.spaces.list.v1',
      { request_id: randId('req'), scope: alphaScope, input: { page: { limit: 20 } } },
      { includeCsrf: false },
    );
    assert(listAll.status === 200 && Array.isArray(listAll.json?.result?.items), `C01_LIST failed: ${listAll.status}`);
    const ids = listAll.json.result.items.map((x) => x.resource_id);
    for (const rid of ['res-alpha-app', 'res-alpha-vip', 'res-alpha-news', 'res-alpha-topic']) {
      assert(ids.includes(rid), `C01_LIST missing ${rid}: ${JSON.stringify(ids)}`);
    }

    const listTopic = await ownerPage.browserContractCall(
      'CR-03.spaces.list.v1',
      { request_id: randId('req'), scope: alphaScope, input: { kind: 'FORUM_TOPIC', page: { limit: 10 } } },
      { includeCsrf: false },
    );
    assert(
      listTopic.status === 200
        && (listTopic.json?.result?.items || []).length === 1
        && listTopic.json.result.items[0].resource_id === 'res-alpha-topic',
      `C01_KIND_FILTER failed: ${JSON.stringify(listTopic.json)}`,
    );

    const listQuery = await ownerPage.browserContractCall(
      'CR-03.spaces.list.v1',
      { request_id: randId('req'), scope: alphaScope, input: { query: 'Advisory', page: { limit: 10 } } },
      { includeCsrf: false },
    );
    assert(
      listQuery.status === 200
        && (listQuery.json?.result?.items || []).some((x) => x.resource_id === 'res-alpha-vip'),
      `C01_QUERY_FILTER failed: ${JSON.stringify(listQuery.json)}`,
    );

    const proj = await ownerPage.browserContractCall(
      'CR-03.spaces.projection.v1',
      { request_id: randId('req'), scope: alphaScope, input: { community_id: 'comm-alpha' } },
      { includeCsrf: false },
    );
    const topicRow = (proj.json?.result?.spaces || []).find((s) => s.resource_id === 'res-alpha-topic');
    assert(
      Boolean(topicRow && topicRow.navigation_only === true && topicRow.acl_scope === 'NAVIGATION_ONLY' && topicRow.eligible_for_request === false),
      `C01_TOPIC_GUARD invalid: ${JSON.stringify(topicRow)}`,
    );

    // Tenant isolation: owner on proj-beta -> 404 NOT_FOUND
    const betaDeny = await ownerPage.browserContractCall(
      'CR-03.spaces.list.v1',
      { request_id: randId('req'), scope: betaScope, input: { page: { limit: 10 } } },
      { includeCsrf: false, expectError: true },
    );
    assert(betaDeny.status === 404 && betaDeny.json?.code === 'NOT_FOUND', `C01_TENANT_ISOLATION expected 404, got ${betaDeny.status}`);

    await ownerPage.scrollBelowHeader('[data-testid="spaces-catalog-grid"]', { extraGap: 8 });
    await ownerPage.captureScreenshot('01_spaces_catalog.png', 320, 320);
    console.log('DEV31_CRITERION_01=PASS');

    // C02: InitialSpacePolicy v2 Publish via Step-Up, Guards, Single-Use Replay, Legacy Pinning Preserved
    setStep('C02_STARTER_POLICY');
    const noProofRes = await ownerPage.browserContractCall(
      'CR-01.initial_spaces.publish.v1',
      {
        request_id: randId('req'),
        scope: alphaScope,
        input: { community_id: 'comm-alpha', initial_space_ids: ['res-alpha-app', 'res-alpha-news'], expected_policy_revision: 1 },
        idempotency_key: randId('idem'),
        expected_version: 1,
      },
      { expectError: true },
    );
    assert(noProofRes.status === 403, `C02_NO_PROOF expected 403, got ${noProofRes.status}`);

    // Moderator lacks CommunityInitialSpacesPublish -> 403
    const modCheckPage = await browser.newIsolatedPage(opts.baseUrl, opts.screenshotDir, { width: 390, height: 844 }, capturedHashes);
    try {
      await modCheckPage.loginSyntheticApi('moderator');
      const modPub = await modCheckPage.browserContractCall(
        'CR-01.initial_spaces.publish.v1',
        {
          request_id: randId('req'),
          scope: alphaScope,
          input: { community_id: 'comm-alpha', initial_space_ids: ['res-alpha-app'], expected_policy_revision: 1 },
          idempotency_key: randId('idem'),
          expected_version: 1,
        },
        { expectError: true },
      );
      assert(modPub.status === 403, `C02_MOD_DENY expected 403, got ${modPub.status}`);

      // Moderator also lacks AccessManage for C05 verification
      const modGrant = await modCheckPage.browserContractCall(
        'CR-08.grant.grant.v1',
        {
          request_id: randId('req'),
          scope: { kind: 'TENANT', tenant_id: 'proj-alpha', resource_id: 'res-alpha-app' },
          input: { resource_id: 'res-alpha-app', subject_selector: 'subj-dev25-member', reason: 'Unauthorized mod grant' },
          idempotency_key: randId('idem'),
        },
        { expectError: true },
      );
      assert(modGrant.status === 403, `C05_MOD_GRANT_DENY expected 403, got ${modGrant.status}`);
    } finally {
      await modCheckPage.close();
    }

    // Mint fresh single-use Step-Up proof bound to comm-alpha
    const pubProof = await mintDirectStepUpProof(
      ownerPage,
      alphaScope,
      'CR-01.initial_spaces.publish.v1',
      'comm-alpha',
    );

    // Reject FORUM_TOPIC in InitialSpacePolicy (409) WITHOUT consuming proof!
    const topicPub = await ownerPage.browserContractCall(
      'CR-01.initial_spaces.publish.v1',
      {
        request_id: randId('req'),
        scope: alphaScope,
        input: { community_id: 'comm-alpha', initial_space_ids: ['res-alpha-app', 'res-alpha-topic'], expected_policy_revision: 1 },
        idempotency_key: randId('idem'),
        expected_version: 1,
        security_references: { proof_id: pubProof },
      },
      { expectError: true },
    );
    assert(topicPub.status === 409, `C02_TOPIC_POLICY expected 409, got ${topicPub.status}`);

    // Verify UI checkbox for FORUM_TOPIC is disabled, toggle res-alpha-vip, paste proof, and publish rev 2
    await ownerPage.waitForSelector('[data-testid="spaces-policy-panel"]');
    const topicDisabled = await ownerPage.evalJs(
      `Boolean(document.querySelector('[data-testid="policy-space-toggle-res-alpha-topic"]')?.disabled)`,
    );
    assert(topicDisabled, 'C02_UI_TOPIC_TOGGLE must be disabled');

    await ownerPage.clickWhenEnabled('[data-testid="policy-space-toggle-res-alpha-vip"]');
    await ownerPage.fillTextField('[data-testid="policy-stepup-proof-input"]', pubProof);
    await ownerPage.clickWhenEnabled('[data-testid="policy-publish-btn"]');
    await ownerPage.waitForCondition(
      `(() => { const t = document.querySelector('[data-testid="policy-active-revision"]')?.textContent || ''; return /\\b2\\b|v2/i.test(t); })()`,
      'policy revision 2 active',
      15_000,
    );
    await ownerPage.waitForSelector('[data-testid="policy-history-list"]');

    // Replay same Step-Up proof -> MUST fail 409 (single-use proof consumed!)
    const replayRes = await ownerPage.browserContractCall(
      'CR-01.initial_spaces.publish.v1',
      {
        request_id: randId('req'),
        scope: alphaScope,
        input: { community_id: 'comm-alpha', initial_space_ids: ['res-alpha-app'], expected_policy_revision: 2 },
        idempotency_key: randId('idem'),
        expected_version: 2,
        security_references: { proof_id: pubProof },
      },
      { expectError: true },
    );
    assert(replayRes.status === 409, `C02_PROOF_REPLAY expected 409, got ${replayRes.status}`);

    // Read rev 1 (SUPERSEDED) and rev 2 (PUBLISHED) + confirm legacy entrant grant untouched
    const readV1 = await ownerPage.browserContractCall(
      'CR-01.initial_spaces.read.v1',
      {
        request_id: randId('req'),
        scope: alphaScope,
        input: { community_id: 'comm-alpha', initial_space_policy_id: 'pol-init-alpha-v1', initial_space_policy_revision: 1 },
      },
      { includeCsrf: false },
    );
    assert(readV1.status === 200 && readV1.json?.result?.state === 'SUPERSEDED', `C02_READ_V1 failed: ${readV1.status}`);

    const readV2 = await ownerPage.browserContractCall(
      'CR-01.initial_spaces.read.v1',
      { request_id: randId('req'), scope: alphaScope, input: { community_id: 'comm-alpha' } },
      { includeCsrf: false },
    );
    assert(
      readV2.status === 200
        && readV2.json?.result?.policy_revision === 2
        && readV2.json?.result?.state === 'PUBLISHED'
        && (readV2.json?.result?.initial_space_ids || []).includes('res-alpha-vip'),
      `C02_READ_V2 mismatch: ${JSON.stringify(readV2.json)}`,
    );

    const legacyGrant = await ownerPage.browserContractCall(
      'CR-08.grant.read.v1',
      { request_id: randId('req'), scope: alphaScope, input: { grant_id: 'grant-alpha-legacy-1' } },
      { includeCsrf: false },
    );
    assert(
      legacyGrant.status === 200
        && legacyGrant.json?.result?.state === 'GRANTED'
        && legacyGrant.json?.result?.version === 1,
      `C02_LEGACY_GRANT mutated: ${JSON.stringify(legacyGrant.json)}`,
    );

    await ownerPage.scrollBelowHeader('[data-testid="spaces-policy-panel"]', { extraGap: 10 });
    await ownerPage.captureScreenshot('02_starter_policy_publish.png', 320, 320);
    console.log('DEV31_CRITERION_02=PASS');

    // C03: Member Interest Tags Save + FORUM_TOPIC Navigation-Only Distinction
    setStep('C03_INTERESTS_TOPICS');
    const memberPage = await browser.newIsolatedPage(opts.baseUrl, opts.screenshotDir, { width: 390, height: 844 }, capturedHashes);
    try {
      await memberPage.loginPersona('member', 'home-member');
      await memberPage.clickWhenEnabled('[data-testid="nav-spaces"]');
      await memberPage.waitSpacesSettled();
      await memberPage.waitForSelector('[data-testid="spaces-interests-section"]');
      await memberPage.clickWhenEnabled('[data-testid="interest-tag-discussion"]');
      await memberPage.clickWhenEnabled('[data-testid="interest-tag-news"]');
      await memberPage.clickWhenEnabled('[data-testid="interests-save-btn"]');
      await memberPage.waitForSelector('[data-testid="interests-save-feedback"]');
      await memberPage.waitForSelector('[data-testid="space-topic-nav-res-alpha-topic"]');
      const hasTopicReqBtn = await memberPage.evalJs(
        `Boolean(document.querySelector('[data-testid="space-request-btn-res-alpha-topic"]'))`,
      );
      assert(!hasTopicReqBtn, 'C03_TOPIC_REQ_BTN must never exist for FORUM_TOPIC');

      const memProj = await memberPage.browserContractCall(
        'CR-03.spaces.projection.v1',
        { request_id: randId('req'), scope: alphaScope, input: { community_id: 'comm-alpha' } },
        { includeCsrf: false },
      );
      const savedTags = memProj.json?.result?.selected_interests || [];
      assert(savedTags.includes('discussion') && savedTags.includes('news'), `C03_TAGS_MISSING: ${JSON.stringify(savedTags)}`);

      await memberPage.scrollBelowHeader('[data-testid="spaces-interests-section"]', { extraGap: 10 });
      await memberPage.captureScreenshot('03_interests_and_topic_nav.png', 320, 320);
      await memberPage.assertCleanRuntime('C03_MEMBER');
    } finally {
      await memberPage.close();
    }
    console.log('DEV31_CRITERION_03=PASS');

    // C04: Additional Private Space Access Request (res-alpha-vip -> CR-06 -> CR-07 APPROVE -> AccessGrant) + FORUM_TOPIC Reject (409)
    setStep('C04_ADDITIONAL_REQUEST');
    // Reject CR-08 grant issuance on FORUM_TOPIC -> 409 INVALID_STATE
    const topicGrantDeny = await ownerPage.browserContractCall(
      'CR-08.grant.grant.v1',
      {
        request_id: randId('req'),
        scope: { kind: 'TENANT', tenant_id: 'proj-alpha', resource_id: 'res-alpha-topic' },
        input: { resource_id: 'res-alpha-topic', subject_selector: 'subj-dev25-member', reason: 'Topic grant must fail' },
        idempotency_key: randId('idem'),
      },
      { expectError: true },
    );
    assert(topicGrantDeny.status === 409, `C04_TOPIC_GRANT expected 409, got ${topicGrantDeny.status}`);

    const appPage = await browser.newIsolatedPage(opts.baseUrl, opts.screenshotDir, { width: 390, height: 844 }, capturedHashes);
    try {
      await appPage.loginPersona('applicant', 'home-applicant');

      // Reject CR-06 additional access request on FORUM_TOPIC -> 409
      const topicReqDeny = await appPage.browserContractCall(
        'CR-06.access.request.v1',
        {
          request_id: randId('req'),
          scope: { kind: 'TENANT', tenant_id: 'proj-alpha', resource_id: 'res-alpha-topic' },
          input: { resource_id: 'res-alpha-topic', kind: 'ADDITIONAL' },
          idempotency_key: randId('idem'),
          expected_version: 1,
        },
        { expectError: true },
      );
      assert(topicReqDeny.status === 409, `C04_TOPIC_REQ expected 409, got ${topicReqDeny.status}`);

      // Open /app/spaces UI -> request additional access to res-alpha-vip -> verify PENDING
      await appPage.clickWhenEnabled('[data-testid="nav-spaces"]');
      await appPage.waitSpacesSettled();
      await appPage.clickWhenEnabled('[data-testid="space-request-btn-res-alpha-vip"]');
      await appPage.waitForSelector('[data-testid="spaces-request-feedback"]');
      await appPage.scrollBelowHeader('[data-testid="space-card-res-alpha-vip"]', { extraGap: 10 });
      await appPage.captureScreenshot('04_additional_space_request.png', 320, 320);

      // Owner approves the ADDITIONAL request on res-alpha-vip -> admission_bridge issues AccessGrant!
      const qPending = await ownerPage.browserContractCall(
        'CR-06.access.projection.v1',
        { request_id: randId('req'), scope: alphaScope, input: { view: 'QUEUE', state_filter: 'PENDING' } },
        { includeCsrf: false },
      );
      const vipReq = (qPending.json?.result?.items || []).find(
        (it) => it.resource_id === 'res-alpha-vip' && it.subject_id === 'subj-dev25-applicant' && it.state === 'PENDING',
      );
      assert(Boolean(vipReq), `C04_VIP_REQ_MISSING: ${JSON.stringify(qPending.json?.result?.items)}`);

      const vipDec = await ownerPage.browserContractCall('CR-07.request.decide.v1', {
        request_id: randId('req'),
        scope: { kind: 'TENANT', tenant_id: 'proj-alpha', resource_id: 'res-alpha-vip' },
        input: { request_id: vipReq.request_id, decision: 'APPROVE', reason: 'Approved VIP advisory space access' },
        idempotency_key: randId('idem'),
        expected_version: Number(vipReq.version || 1),
      });
      assert(vipDec.status === 200 && vipDec.json?.result?.decision === 'APPROVE', `C04_VIP_APPROVE failed: ${vipDec.status}`);

      const vipGrants = await ownerPage.browserContractCall(
        'CR-08.grant.list.v1',
        {
          request_id: randId('req'),
          scope: { kind: 'TENANT', tenant_id: 'proj-alpha', resource_id: 'res-alpha-vip' },
          input: { resource_id: 'res-alpha-vip', subject_id: 'subj-dev25-applicant', page: { limit: 10 } },
        },
        { includeCsrf: false },
      );
      const gIds = vipGrants.json?.result?.grant_ids || [];
      assert(vipGrants.status === 200 && gIds.length >= 1, `C04_VIP_GRANT_MISSING: ${JSON.stringify(vipGrants.json)}`);
      additionalVipGrantId = gIds[0];
      console.log('DEV31_CRITERION_04=PASS');

      // C05: Direct Grant Issuance via UI + Idempotency + Honest Observation (!= PRESENT) + Operation Read
      setStep('C05_GRANT_ISSUED');
      await ownerPage.waitForSelector('[data-testid="spaces-grants-panel"]');
      await ownerPage.selectOptionWhenPresent('[data-testid="grant-resource-select"]', 'res-alpha-app');
      await ownerPage.fillTextField('[data-testid="grant-subject-input"]', 'subj-dev25-member');
      await ownerPage.fillTextField('[data-testid="grant-reason-input"]', 'Direct App Section access for member');
      await ownerPage.clickWhenEnabled('[data-testid="grant-submit-btn"]');
      await ownerPage.waitForSelector('[data-testid="spaces-grants-panel"] .state-panel--ok', 15_000);

      const appGrants = await ownerPage.browserContractCall(
        'CR-08.grant.list.v1',
        {
          request_id: randId('req'),
          scope: { kind: 'TENANT', tenant_id: 'proj-alpha', resource_id: 'res-alpha-app' },
          input: { resource_id: 'res-alpha-app', subject_id: 'subj-dev25-member', page: { limit: 10 } },
        },
        { includeCsrf: false },
      );
      assert(appGrants.status === 200 && (appGrants.json?.result?.grant_ids || []).length >= 1, `C05_APP_GRANT_MISSING: ${JSON.stringify(appGrants.json)}`);
      directAppGrantId = appGrants.json.result.grant_ids[0];
      await ownerPage.waitForSelector(`[data-testid="grant-card-${directAppGrantId}"]`);

      const gRead = await ownerPage.browserContractCall(
        'CR-08.grant.read.v1',
        { request_id: randId('req'), scope: alphaScope, input: { grant_id: directAppGrantId } },
        { includeCsrf: false },
      );
      assert(
        gRead.status === 200
          && gRead.json?.result?.state === 'GRANTED'
          && gRead.json?.result?.version === 1
          && gRead.json?.result?.observation_state !== 'PRESENT',
        `C05_GRANT_READ mismatch: ${JSON.stringify(gRead.json)}`,
      );

      // Direct grant on res-alpha-news + idempotency replay + CR-10.operation.read.v1
      const newsIdem = randId('idem-news-grant');
      const newsBody = {
        request_id: randId('req'),
        scope: { kind: 'TENANT', tenant_id: 'proj-alpha', resource_id: 'res-alpha-news' },
        input: { resource_id: 'res-alpha-news', subject_selector: 'subj-dev25-member', reason: 'Direct news channel grant' },
        idempotency_key: newsIdem,
      };
      const news1 = await ownerPage.browserContractCall('CR-08.grant.grant.v1', newsBody);
      assert(news1.status === 200 && news1.json?.result?.state === 'GRANTED' && news1.json?.result?.operation_id, `C05_NEWS_GRANT failed: ${news1.status}`);
      directNewsGrantId = news1.json.result.grant_id;
      const newsReplay = await ownerPage.browserContractCall('CR-08.grant.grant.v1', { ...newsBody, request_id: randId('req') });
      assert(newsReplay.status === 200 && newsReplay.json?.result?.grant_id === directNewsGrantId, `C05_IDEM_REPLAY failed: ${newsReplay.status}`);
      const opRead = await ownerPage.browserContractCall(
        'CR-10.operation.read.v1',
        { request_id: randId('req'), scope: { kind: 'TENANT', tenant_id: 'proj-alpha', resource_id: 'res-alpha-news' }, input: { operation_id: news1.json.result.operation_id } },
        { includeCsrf: false },
      );
      assert(opRead.status === 200 && opRead.json?.result?.operation_id === news1.json.result.operation_id, `C05_OP_READ failed: ${opRead.status}`);

      await ownerPage.clickWhenEnabled('[data-testid="spaces-refresh-btn"]');
      await ownerPage.waitSpacesSettled();
      await ownerPage.scrollBelowHeader(`[data-testid="grant-card-${directAppGrantId}"]`, { extraGap: 12 });
      await ownerPage.captureScreenshot('05_grant_issued.png', 320, 320);
      console.log('DEV31_CRITERION_05=PASS');

      // C06: Grant Revoke, Grant Expire, CAS 409 VERSION_CONFLICT & Terminal 409 INVALID_STATE
      setStep('C06_GRANT_REVOKE_EXPIRE');
      // Stale CAS expected_version=99 -> 409 VERSION_CONFLICT
      const staleRev = await ownerPage.browserContractCall(
        'CR-08.grant.revoke.v1',
        {
          request_id: randId('req'),
          scope: alphaScope,
          input: { grant_id: 'grant-alpha-seed-1', reason: 'Stale CAS revoke test' },
          idempotency_key: randId('idem'),
          expected_version: 99,
        },
        { expectError: true },
      );
      assert(staleRev.status === 409 && staleRev.json?.code === 'VERSION_CONFLICT', `C06_CAS expected 409 VERSION_CONFLICT, got ${staleRev.status} ${staleRev.json?.code}`);

      // Revoke grant-alpha-seed-1 via UI -> REVOKED v2
      await ownerPage.clickWhenEnabled('[data-testid="grant-revoke-grant-alpha-seed-1"]');
      await ownerPage.waitForCondition(
        `!document.querySelector('[data-testid="grant-revoke-grant-alpha-seed-1"]')`,
        'grant-alpha-seed-1 revoked in UI',
        15_000,
      );
      const revRead = await ownerPage.browserContractCall(
        'CR-08.grant.read.v1',
        { request_id: randId('req'), scope: alphaScope, input: { grant_id: 'grant-alpha-seed-1' } },
        { includeCsrf: false },
      );
      assert(revRead.status === 200 && revRead.json?.result?.state === 'REVOKED' && revRead.json?.result?.version === 2, `C06_REVOKED mismatch: ${JSON.stringify(revRead.json)}`);

      // Repeat revoke on terminal REVOKED grant -> 409 INVALID_STATE
      const repRev = await ownerPage.browserContractCall(
        'CR-08.grant.revoke.v1',
        {
          request_id: randId('req'),
          scope: alphaScope,
          input: { grant_id: 'grant-alpha-seed-1', reason: 'Duplicate revoke must fail' },
          idempotency_key: randId('idem'),
          expected_version: 2,
        },
        { expectError: true },
      );
      assert(repRev.status === 409 && repRev.json?.code === 'INVALID_STATE', `C06_REPEAT_REVOKE expected 409 INVALID_STATE, got ${repRev.status}`);

      // Expire directAppGrantId via UI -> EXPIRED v2
      await ownerPage.clickWhenEnabled(`[data-testid="grant-expire-${directAppGrantId}"]`);
      await ownerPage.waitForCondition(
        `!document.querySelector('[data-testid="grant-expire-${directAppGrantId}"]')`,
        'directAppGrantId expired in UI',
        15_000,
      );
      const expRead = await ownerPage.browserContractCall(
        'CR-08.grant.read.v1',
        { request_id: randId('req'), scope: alphaScope, input: { grant_id: directAppGrantId } },
        { includeCsrf: false },
      );
      assert(expRead.status === 200 && expRead.json?.result?.state === 'EXPIRED' && expRead.json?.result?.version === 2, `C06_EXPIRED mismatch: ${JSON.stringify(expRead.json)}`);

      // Repeat expire on terminal EXPIRED grant -> 409 INVALID_STATE
      const repExp = await ownerPage.browserContractCall(
        'CR-08.grant.expire.v1',
        {
          request_id: randId('req'),
          scope: alphaScope,
          input: { grant_id: directAppGrantId, reason: 'Duplicate expire must fail' },
          idempotency_key: randId('idem'),
          expected_version: 2,
        },
        { expectError: true },
      );
      assert(repExp.status === 409 && repExp.json?.code === 'INVALID_STATE', `C06_REPEAT_EXPIRE expected 409 INVALID_STATE, got ${repExp.status}`);

      await ownerPage.scrollBelowHeader('[data-testid="grant-card-grant-alpha-seed-1"]', { extraGap: 10 });
      await ownerPage.captureScreenshot('06_grant_revoked_expired.png', 320, 320);
      console.log('DEV31_CRITERION_06=PASS');

      // C07: Active Sanction Blocks Grant (409) & Never Lifted + Onboarding Approval Pins Rev 2 -> OnboardingStatusView Row 3
      setStep('C07_SANCTION_AND_ONBOARDING_GRANTS');
      const eProj = await ownerPage.browserContractCall(
        'CR-04.entry.projection.v1',
        { request_id: randId('req'), scope: alphaPrimaryScope, input: { resource_id: 'res-alpha-1', view: 'ADMIN', subject_id: 'sub-applicant-2' } },
        { includeCsrf: false },
      );
      const polVer = Number(eProj.json?.result?.policy?.version || 1);
      const applySanction = await ownerPage.browserContractCall('CR-08.restriction.apply.v1', {
        request_id: randId('req'),
        scope: alphaPrimaryScope,
        input: {
          resource_id: 'res-alpha-1',
          subject_selector: 'sub-applicant-2',
          cause: 'MANUAL',
          until: new Date(Date.now() + 7 * 86400 * 1000).toISOString().replace(/\.\d{3}Z$/, 'Z'),
          reason: 'Manual sanction blocks grants',
        },
        idempotency_key: randId('idem'),
        expected_version: polVer,
      });
      assert(applySanction.status === 200, `C07_APPLY_SANCTION failed: ${applySanction.status} ${JSON.stringify(applySanction.json)}`);

      const blockedGrant = await ownerPage.browserContractCall(
        'CR-08.grant.grant.v1',
        {
          request_id: randId('req'),
          scope: { kind: 'TENANT', tenant_id: 'proj-alpha', resource_id: 'res-alpha-news' },
          input: { resource_id: 'res-alpha-news', subject_selector: 'sub-applicant-2', reason: 'Should be blocked by active sanction' },
          idempotency_key: randId('idem'),
        },
        { expectError: true },
      );
      assert(blockedGrant.status === 409 && blockedGrant.json?.code === 'INVALID_STATE', `C07_SANCTION_BLOCK expected 409 INVALID_STATE, got ${blockedGrant.status} ${blockedGrant.json?.code}`);

      // Confirm MANUAL sanction is still IN_FORCE
      const eAfter = await ownerPage.browserContractCall(
        'CR-04.entry.projection.v1',
        { request_id: randId('req'), scope: alphaPrimaryScope, input: { resource_id: 'res-alpha-1', view: 'ADMIN', subject_id: 'sub-applicant-2' } },
        { includeCsrf: false },
      );
      assert(
        (eAfter.json?.result?.restrictions || []).some((r) => r.cause === 'MANUAL' && r.state === 'IN_FORCE'),
        `C07_SANCTION_PRESERVED failed: ${JSON.stringify(eAfter.json?.result?.restrictions)}`,
      );

      // Applicant submits onboarding -> Owner approves JOIN -> admission_bridge pins rev 2 starter grants!
      const stOnb = await appPage.browserContractCall('CR-04.onboarding.start.v1', {
        request_id: randId('req'),
        scope: alphaScope,
        input: { community_id: 'comm-alpha' },
        idempotency_key: randId('idem'),
        expected_version: 1,
      });
      assert(stOnb.status === 200 && stOnb.json?.result?.submission_id, `C07_ONB_START failed: ${stOnb.status}`);
      applicantSubId = stOnb.json.result.submission_id;

      const subOnb = await appPage.browserContractCall('CR-05.source.submit.v1', {
        request_id: randId('req'),
        scope: alphaScope,
        input: {
          submission_id: applicantSubId,
          form_version: Number(stOnb.json.result.form_version || 1),
          answer: { choice_id: 'ch-telegram-channel' },
          rules_version: 1,
          accepted_rules: true,
        },
        idempotency_key: randId('idem'),
        expected_version: Number(stOnb.json.result.version || 1),
      });
      assert(subOnb.status === 200 && subOnb.json?.result?.state === 'SUBMITTED', `C07_ONB_SUBMIT failed: ${subOnb.status}`);

      const qJoin = await ownerPage.browserContractCall(
        'CR-06.access.projection.v1',
        { request_id: randId('req'), scope: alphaScope, input: { view: 'QUEUE', state_filter: 'PENDING' } },
        { includeCsrf: false },
      );
      const joinItem = (qJoin.json?.result?.items || []).find(
        (it) => it.subject_id === 'subj-dev25-applicant' && it.submission_id === applicantSubId && it.state === 'PENDING',
      );
      assert(Boolean(joinItem), `C07_JOIN_REQ_MISSING sub=${applicantSubId}`);

      const joinApprove = await ownerPage.browserContractCall('CR-07.request.decide.v1', {
        request_id: randId('req'),
        scope: alphaPrimaryScope,
        input: { request_id: joinItem.request_id, decision: 'APPROVE', reason: 'Admitted under starter policy v2' },
        idempotency_key: randId('idem'),
        expected_version: Number(joinItem.version || 1),
      });
      assert(joinApprove.status === 200 && joinApprove.json?.result?.decision === 'APPROVE', `C07_JOIN_APPROVE failed: ${joinApprove.status}`);

      // Verify SELF projection includes access_grants, starter_policy_pin (rev 2), initial_spaces_summary & honest observation_state
      const selfProj = await appPage.browserContractCall(
        'CR-04.onboarding.projection.v1',
        { request_id: randId('req'), scope: alphaScope, input: { community_id: 'comm-alpha', view: 'SELF' } },
        { includeCsrf: false },
      );
      const sr = selfProj.json?.result;
      assert(
        selfProj.status === 200
          && sr?.starter_policy_pin?.policy_revision === 2
          && Array.isArray(sr?.access_grants) && sr.access_grants.length >= 2
          && Boolean(sr?.initial_spaces_summary)
          && sr.access_grants.every((g) => g.observation_state !== 'PRESENT'),
        `C07_SELF_GRANTS mismatch: ${JSON.stringify(sr)}`,
      );

      // Navigate Applicant UI to OnboardingStatusView for comm-alpha (explicitly select comm-alpha!)
      await appPage.clickWhenEnabled('[data-testid="nav-community"]');
      await appPage.waitForSelector('[data-testid="onb-ws-community-select"]', 15_000);
      await appPage.selectOptionWhenPresent('[data-testid="onb-ws-community-select"]', 'comm-alpha');
      await appPage.clickWhenEnabled('[data-testid="onb-ws-step-status"]');
      await appPage.waitForSelector('[data-testid="onboarding-starter-pin"]', 15_000);
      await appPage.waitForSelector('[data-testid="onboarding-grants-list"]', 15_000);
      await appPage.scrollBelowHeader('[data-testid="onboarding-starter-pin"]', { extraGap: 10 });
      await appPage.captureScreenshot('07_onboarding_grant_status.png', 320, 320);

      await appPage.assertCleanRuntime('C04_07_APPLICANT');
      await appPage.assertNoSecretLeaks('C04_07_APPLICANT');
      console.log('DEV31_CRITERION_07=PASS');
    } finally {
      await appPage.close();
    }

    await ownerPage.assertCleanRuntime('C01_07_OWNER');
    await ownerPage.assertNoSecretLeaks('C01_07_OWNER');
  } finally {
    await ownerPage.close();
  }

  fs.mkdirSync(path.dirname(opts.stateFile), { recursive: true });
  fs.writeFileSync(
    opts.stateFile,
    JSON.stringify({ directAppGrantId, directNewsGrantId, additionalVipGrantId, applicantSubId, capturedHashes }),
    { mode: 0o600 },
  );
}

// ============================================================================
// Phase 2: Core Instance #2 on Fresh Port After SIGTERM Restart (C08..C10 + PNGs 08..10)
// ============================================================================

async function runPhase2(browser, opts) {
  setStep('C08_RESTART_AND_MOBILE_320');
  assert(fs.existsSync(opts.stateFile), 'Phase 2 requires state file from Phase 1');
  const persisted = JSON.parse(fs.readFileSync(opts.stateFile, 'utf8'));
  const alphaScope = { kind: 'TENANT', tenant_id: 'proj-alpha' };
  const capturedHashes = { ...(persisted.capturedHashes || {}) };

  // Verify post-restart persistence across all DEV-31 modules
  const owner2 = await browser.newIsolatedPage(opts.baseUrl, opts.screenshotDir, { width: 320, height: 640 }, capturedHashes);
  try {
    await owner2.loginPersona('owner', 'home-owner');

    const polPost = await owner2.browserContractCall(
      'CR-01.initial_spaces.read.v1',
      { request_id: randId('req'), scope: alphaScope, input: { community_id: 'comm-alpha' } },
      { includeCsrf: false },
    );
    assert(
      polPost.status === 200 && polPost.json?.result?.policy_revision === 2 && polPost.json?.result?.state === 'PUBLISHED',
      `C08_POL_POST failed: ${JSON.stringify(polPost.json)}`,
    );

    const legPost = await owner2.browserContractCall(
      'CR-08.grant.read.v1',
      { request_id: randId('req'), scope: alphaScope, input: { grant_id: 'grant-alpha-legacy-1' } },
      { includeCsrf: false },
    );
    assert(legPost.status === 200 && legPost.json?.result?.state === 'GRANTED' && legPost.json?.result?.version === 1, 'C08_LEGACY_POST');

    const revPost = await owner2.browserContractCall(
      'CR-08.grant.read.v1',
      { request_id: randId('req'), scope: alphaScope, input: { grant_id: 'grant-alpha-seed-1' } },
      { includeCsrf: false },
    );
    assert(revPost.status === 200 && revPost.json?.result?.state === 'REVOKED' && revPost.json?.result?.version === 2, 'C08_REVOKED_POST');

    const expPost = await owner2.browserContractCall(
      'CR-08.grant.read.v1',
      { request_id: randId('req'), scope: alphaScope, input: { grant_id: persisted.directAppGrantId } },
      { includeCsrf: false },
    );
    assert(expPost.status === 200 && expPost.json?.result?.state === 'EXPIRED' && expPost.json?.result?.version === 2, 'C08_EXPIRED_POST');

    const newsPost = await owner2.browserContractCall(
      'CR-08.grant.read.v1',
      { request_id: randId('req'), scope: alphaScope, input: { grant_id: persisted.directNewsGrantId } },
      { includeCsrf: false },
    );
    assert(newsPost.status === 200 && newsPost.json?.result?.state === 'GRANTED' && newsPost.json?.result?.version === 1, 'C08_NEWS_POST');

    // Member saved interests persisted across restart
    const mem2 = await browser.newIsolatedPage(opts.baseUrl, opts.screenshotDir, { width: 390, height: 844 }, capturedHashes);
    try {
      await mem2.loginSyntheticApi('member');
      const mProj = await mem2.browserContractCall(
        'CR-03.spaces.projection.v1',
        { request_id: randId('req'), scope: alphaScope, input: { community_id: 'comm-alpha' } },
        { includeCsrf: false },
      );
      const tags = mProj.json?.result?.selected_interests || [];
      assert(tags.includes('discussion') && tags.includes('news'), `C08_INTERESTS_POST missing: ${JSON.stringify(tags)}`);
    } finally {
      await mem2.close();
    }

    // Applicant pinned rev 2 starter grants persisted across restart
    const app2 = await browser.newIsolatedPage(opts.baseUrl, opts.screenshotDir, { width: 390, height: 844 }, capturedHashes);
    try {
      await app2.loginSyntheticApi('applicant');
      const sPost = await app2.browserContractCall(
        'CR-04.onboarding.projection.v1',
        { request_id: randId('req'), scope: alphaScope, input: { community_id: 'comm-alpha', view: 'SELF' } },
        { includeCsrf: false },
      );
      assert(
        sPost.status === 200
          && sPost.json?.result?.starter_policy_pin?.policy_revision === 2
          && (sPost.json?.result?.access_grants || []).length >= 2,
        `C08_SELF_POST mismatch: ${JSON.stringify(sPost.json?.result)}`,
      );
    } finally {
      await app2.close();
    }

    // C08 Mobile 320x640 check + 08_mobile_320px.png
    await owner2.clickWhenEnabled('[data-testid="nav-spaces"]');
    await owner2.waitSpacesSettled();
    await owner2.assertNoHorizontalOverflow('C08_320PX', true);
    await owner2.evalJs(`window.scrollTo(0, 0)`);
    await sleep(120);
    await owner2.captureScreenshot('08_mobile_320px.png', 320, 320);
    console.log('DEV31_CRITERION_08=PASS');

    // C09: Desktop 1280x800 layout + Keyboard Tab traversal + Offline banner recovery -> 09_desktop_spaces.png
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
    await owner2.captureScreenshot('09_desktop_spaces.png', 1200, 600);

    owner2.allowExpectedNetworkErrors = true;
    try {
      await owner2.send('Network.emulateNetworkConditions', { offline: true, latency: 0, downloadThroughput: 0, uploadThroughput: 0 });
      await owner2.clickWhenEnabled('[data-testid="spaces-refresh-btn"]');
      await owner2.waitForSelector('[data-testid="spaces-offline-banner"]', 12_000);
    } finally {
      await owner2.send('Network.emulateNetworkConditions', { offline: false, latency: 0, downloadThroughput: -1, uploadThroughput: -1 });
      owner2.allowExpectedNetworkErrors = false;
    }
    await owner2.clickWhenEnabled('[data-testid="spaces-refresh-btn"]');
    await owner2.waitSpacesSettled();
    console.log('DEV31_CRITERION_09=PASS');

    // C10: English Locale (0 Cyrillic, 0 raw i18n keys) -> 10_english_spaces.png + DEV31_SPACES_MATRIX_JSON
    setStep('C10_ENGLISH_AND_MATRIX');
    await owner2.setViewport(390, 844);
    await sleep(140);
    await owner2.clickWhenEnabled('[data-testid="lang-quick-toggle"]');
    await owner2.waitForCondition(
      `(() => {
        const b = document.querySelector('[data-testid="lang-quick-toggle"]');
        const txt = document.querySelector('[data-testid="spaces-view"]')?.innerText || '';
        return Boolean(b && !b.disabled && txt.length > 40 && !/[А-Яа-яЁё]/.test(txt));
      })()`,
      'EN spaces view settled with 0 Cyrillic',
      15_000,
    );
    const enText = await owner2.evalJs(`document.querySelector('[data-testid="spaces-view"]')?.innerText || ''`);
    assert(!/[А-Яа-яЁё]/.test(enText), `C10_EN_CYRILLIC leaked in spaces-view`);
    assert(!/\bspaces\.[a-z]+\.[a-z]+/i.test(enText), `C10_EN_RAW_KEY leaked in spaces-view`);
    await owner2.evalJs(`window.scrollTo(0, 0)`);
    await sleep(120);
    await owner2.captureScreenshot('10_english_spaces.png', 320, 320);

    await owner2.assertCleanRuntime('C08_10_OWNER');
    await owner2.assertNoSecretLeaks('C08_10_OWNER');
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
      'FC-SPACE-STARTER': 'PASS',
      'FC-SPACE-INTEREST': 'PASS',
      'FC-SPACE-REQUEST': 'PASS',
      'FC-SPACE-GRANT': 'PASS',
      'FC-SPACE-RESOURCE-GUARD': 'PASS',
    },
    restart_persisted: true,
    scenarios_count: 10,
    matrix: {
      c01_catalog_filters_topic_nav_tenant_isolation: 'PASS',
      c02_starter_policy_stepup_replay_legacy_pin: 'PASS',
      c03_member_interests_and_topic_nav_only: 'PASS',
      c04_additional_vip_request_approval_and_topic_409: 'PASS',
      c05_direct_grant_idempotency_rbac_honest_observation: 'PASS',
      c06_grant_revoke_expire_cas_409_terminal_409: 'PASS',
      c07_sanction_blocks_grant_and_onboarding_row3_pin: 'PASS',
      c08_post_restart_pg_durability_and_mobile_320px: 'PASS',
      c09_desktop_1280px_tab_focus_and_offline_banner: 'PASS',
      c10_english_locale_clean_runtime_and_10_pngs: 'PASS',
    },
  };
  console.log(`DEV31_SPACES_MATRIX_JSON=${JSON.stringify(matrixPayload)}`);
  console.log('DEV31_CRITERION_10=PASS');
  console.log('TELEGRAM_LIVE_GUI_NOT_RUN=true');
}

async function main() {
  const opts = parseArgs(process.argv);
  const _adapterToken = readAdapterToken(opts.adapterSecretFile);
  const chromePath = findChromeBinary(opts.chromeBin);
  const debugPort = await allocateLoopbackPort();
  const userDataDir = path.join(
    path.dirname(opts.stateFile),
    `chrome-profile-dev31-p${opts.phase}-${crypto.randomBytes(4).toString('hex')}`,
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
  console.error(`DEV31_BROWSER_FAIL: ${currentStepTag}: ${msg}`);
  process.exit(1);
});
