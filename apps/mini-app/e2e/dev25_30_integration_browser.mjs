#!/usr/bin/env node
/**
 * DEV-25–30 Combined Functional Integration Closure Browser E2E (`dev25_30_integration_browser.mjs`).
 *
 * Pure Node 22.14.0 ESM (zero npm dependencies).
 * Exercises all 10 connected integration closure scenarios (`C01`–`C10`) against real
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
  '01_entry_roles.png',
  '02_projects_team_bots.png',
  '03_forms_onboarding.png',
  '04_attribution_analytics.png',
  '05_entry_policies.png',
  '06_guard_fallback.png',
  '07_decision_queue.png',
  '08_override_applicant_status.png',
  '09_post_restart_persistence.png',
  '10_desktop_overview.png',
];

const SEEDED_ALPHA_REQ_ID = 'areq-dev30-alpha-1';
const APPROVE_REASON = 'Verified applicant profile for Alpha Supergroup';
const DECLINE_REASON = 'Additional verification required before admission';
const OVERRIDE_REASON = 'Owner approved after secondary profile verification';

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

function synthToken(suffix) {
  return `${['DEV26', 'TEST'].join('_')}:${suffix}`;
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
    process.env.INT25_30_CHROME_BIN,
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

async function postEntryEvent(baseUrl, adapterToken, payload) {
  return httpJson(`${baseUrl}/v2/testing/entry-event`, {
    method: 'POST',
    headers: {
      'Content-Type': 'application/json',
      'X-Functional-Session-Token': adapterToken,
    },
    body: JSON.stringify(payload),
  });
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
      testids: [...document.querySelectorAll('[data-testid]')].slice(0, 45).map((e) => e.getAttribute('data-testid')),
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

  async getCookies() {
    const res = await this.send('Network.getCookies', { urls: [this.baseUrl] });
    return res.cookies || [];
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

  async completeStepUp(prefix) {
    const resetSel = `[data-testid="${prefix}-reset-btn"]`;
    const hasReset = await this.evalJs(`Boolean(document.querySelector(${JSON.stringify(resetSel)}))`);
    if (hasReset) await this.clickWhenEnabled(resetSel);
    await this.clickWhenEnabled(`[data-testid="${prefix}-start-btn"]`);
    await this.waitForSelector(`[data-testid="${prefix}-proof-id"]`, 15_000);
    await sleep(100);
  }

  async waitEntrySettled(panelTestId) {
    await this.waitForCondition(
      `!document.querySelector('[data-testid="entry-loading"]') && Boolean(document.querySelector(${JSON.stringify(`[data-testid="${panelTestId}"]`)}))`,
      `entry settled (${panelTestId})`,
      15_000,
    );
    await sleep(80);
  }

  async waitQueueSettled() {
    await this.waitForCondition(
      `!document.querySelector('[data-testid="queue-loading-state"]') && Boolean(document.querySelector('[data-testid="decision-queue-view"]')) && Boolean(document.querySelector('[data-testid="queue-items-list"], [data-testid="queue-empty-state"]'))`,
      'queue settled',
      15_000,
    );
    await sleep(100);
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

  async assertNoHorizontalOverflow(label) {
    const m = await this.evalJs(`(() => {
      const innerW = window.innerWidth;
      const scrollW = document.documentElement.scrollWidth;
      const boxViolations = [];
      for (const el of document.querySelectorAll('main select, main .select, main .card')) {
        const st = window.getComputedStyle(el);
        if (st.display === 'none' || st.visibility === 'hidden') continue;
        const r = el.getBoundingClientRect();
        if (r.width === 0 || r.height === 0) continue;
        const id = el.getAttribute('data-testid') || el.id || el.tagName;
        if (r.right > innerW + 1) boxViolations.push(id + ':right=' + Math.round(r.right) + '>innerW=' + innerW);
      }
      return { scrollW, innerW, boxViolations };
    })()`);
    assert(m.scrollW <= m.innerW + 1, `${label}: overflow scrollW=${m.scrollW} > innerW=${m.innerW}`);
    assert(m.boxViolations.length === 0, `${label}: select/card overflow: ${m.boxViolations.join(', ')}`);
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
    console.log(`INT25_30_SCREENSHOT ${filename} bytes=${buf.length} dims=${width}x${height} sha256=${sha256}`);
    return sha256;
  }

  async close() {
    for (const u of this.unsubs) u();
    this.unsubs = [];
    await this.browser.send('Target.closeTarget', { targetId: this.targetId }).catch(() => {});
    await this.browser.send('Target.disposeBrowserContext', { browserContextId: this.browserContextId }).catch(() => {});
  }
}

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
// Phase 1: Core Instance #1 (C01..C09 + PNGs 01..08)
// ============================================================================

async function runPhase1(browser, opts, adapterToken) {
  console.log(`INT25_30_BROWSER_VERSIONS node=${process.version} chrome=${browser.browserVersion}`);
  const alphaScope = { kind: 'TENANT', tenant_id: 'proj-alpha' };
  const alphaPrimaryScope = { kind: 'TENANT', tenant_id: 'proj-alpha', resource_id: 'res-alpha-1' };
  const capturedHashes = {};

  // C01: Launch, CSP, SPA routes & vendored telegram-web-app.js
  setStep('C01_LAUNCH_CSP');
  const htmlRes = await httpJson(`${opts.baseUrl}/app/`, { method: 'GET' });
  assert(htmlRes.status === 200, `C01_HTML expected 200, got ${htmlRes.status}`);
  const csp = htmlRes.headers.get('content-security-policy') || '';
  assert(csp.includes("default-src 'self'") && !csp.includes('unsafe-eval'), 'C01_CSP invalid');
  for (const r of ['/app/entry', '/app/queue']) {
    const spa = await httpJson(`${opts.baseUrl}${r}`, { method: 'GET' });
    assert(spa.status === 200 && (spa.headers.get('content-type') || '').includes('text/html'), `C01_SPA ${r}`);
  }
  const vendorRes = await httpJson(`${opts.baseUrl}/app/vendor/telegram-web-app.js`, { method: 'GET' });
  assert(vendorRes.status === 200 && (vendorRes.headers.get('cache-control') || '').includes('immutable'), 'C01_VENDOR');
  console.log('INT25_30_CRITERION_01=PASS');

  // C02: Auth lifecycle (establish/read/refresh/revoke) + Owner -> Moderator -> Applicant + RU/EN toggle
  setStep('C02_AUTH_ROLES');
  const authPage = await browser.newIsolatedPage(opts.baseUrl, opts.screenshotDir, { width: 390, height: 844 }, capturedHashes);
  try {
    await authPage.loginPersona('owner', 'home-owner');
    assert(await authPage.evalJs(`Boolean(window.Telegram && window.Telegram.WebApp)`), 'C02_TG_BRIDGE missing');
    await authPage.clickWhenEnabled('[data-testid="lang-quick-toggle"]');
    await authPage.waitForCondition(
      `(() => { const b = document.querySelector('[data-testid="lang-quick-toggle"]'); return Boolean(b && !b.disabled); })()`,
      'EN toggle settled',
    );
    await authPage.scrollBelowHeader('[data-testid="home-owner"]', { extraGap: 10 });
    await authPage.captureScreenshot('01_entry_roles.png', 320, 320);
    await authPage.clickWhenEnabled('[data-testid="lang-quick-toggle"]');
    await authPage.waitForCondition(
      `(() => { const b = document.querySelector('[data-testid="lang-quick-toggle"]'); return Boolean(b && !b.disabled); })()`,
      'RU toggle restored',
    );

    const sRead = await authPage.browserContractCall(
      'CR-02.session.read.v1',
      { request_id: randId('req'), scope: { kind: 'GLOBAL_OWNER' }, input: {} },
      { includeCsrf: false },
    );
    assert(sRead.status === 200 && Boolean(sRead.json?.result?.subject_id), `C02_SESS_READ failed: ${sRead.status}`);
    const cookies = await authPage.getCookies();
    const sessCookie = cookies.find((c) => c.name === 'genezis_session');
    assert(Boolean(sessCookie && sessCookie.httpOnly), 'C02_COOKIE missing HttpOnly genezis_session');
    const sid = sessCookie.value.split('.')[1];
    assert(Boolean(sid && sid.startsWith('sess-')), 'C02_COOKIE session_id missing from genezis_session cookie');
    const sVer = Number(sRead.json.result.version || 1);

    const noCsrf = await authPage.browserContractCall(
      'CR-02.session.refresh.v1',
      { request_id: randId('req'), scope: { kind: 'GLOBAL_OWNER' }, input: { session_id: sid }, idempotency_key: randId('idem'), expected_version: sVer },
      { includeCsrf: false, expectError: true },
    );
    assert(noCsrf.status === 403, `C02_CSRF expected 403, got ${noCsrf.status}`);

    const sRef = await authPage.browserContractCall('CR-02.session.refresh.v1', {
      request_id: randId('req'),
      scope: { kind: 'GLOBAL_OWNER' },
      input: { session_id: sid },
      idempotency_key: randId('idem'),
      expected_version: sVer,
    });
    assert(sRef.status === 200, `C02_REFRESH failed: ${sRef.status}`);
    const sRev = await authPage.browserContractCall('CR-02.session.revoke.v1', {
      request_id: randId('req'),
      scope: { kind: 'GLOBAL_OWNER' },
      input: { session_id: sid },
      idempotency_key: randId('idem'),
      expected_version: Number(sRef.json?.result?.version || sVer + 1),
    });
    assert(sRev.status === 200, `C02_REVOKE failed: ${sRev.status}`);
    await authPage.assertCleanRuntime('C02_AUTH');
  } finally {
    await authPage.close();
  }

  for (const [persona, homeId, hasQueue] of [
    ['moderator', 'home-moderator', true],
    ['applicant', 'home-applicant', false],
  ]) {
    const p = await browser.newIsolatedPage(opts.baseUrl, opts.screenshotDir, { width: 390, height: 844 }, capturedHashes);
    try {
      await p.loginPersona(persona, homeId);
      const qVisible = await p.evalJs(`Boolean(document.querySelector('[data-testid="nav-queue"]'))`);
      assert(qVisible === hasQueue, `C02_ROLE_${persona} nav-queue expected ${hasQueue}, got ${qVisible}`);
    } finally {
      await p.close();
    }
  }
  console.log('INT25_30_CRITERION_02=PASS');

  // Shared owner page for C03..C07 + C09 override
  const ownerPage = await browser.newIsolatedPage(opts.baseUrl, opts.screenshotDir, { width: 390, height: 844 }, capturedHashes);
  let activeBindingId = '';
  let applicantSubId = '';
  let applicantReqId = '';
  let strictGuardQueryId = '';
  let reminderOpId = '';

  try {
    // C03: Projects, Team, Resources, Encrypted Bot Custody, Binding Stage/Activate & Raw Bot Token Reject (403)
    setStep('C03_PROJECTS_TEAM_BOTS');
    await ownerPage.loginPersona('owner', 'home-owner');
    await ownerPage.clickWhenEnabled('[data-testid="nav-team"]');
    await ownerPage.waitForSelector('[data-testid="team-view"]');
    const teamList = await ownerPage.browserContractCall(
      'CR-12.team.list.v1',
      { request_id: randId('req'), scope: alphaScope, input: {} },
      { includeCsrf: false },
    );
    assert(teamList.status === 200, `C03_TEAM_LIST failed: ${teamList.status}`);

    // Reject raw bot token masquerading as owner identity proof -> 403 BOT_TOKEN_NOT_OWNER_IDENTITY
    const rawTokDeny = await ownerPage.browserContractCall(
      'CR-02.bootstrap.session.establish.v1',
      {
        request_id: randId('req'),
        idempotency_key: randId('idem'),
        expected_version: 1,
        scope: { kind: 'GLOBAL_OWNER' },
        input: {
          bootstrap_audience: 'mini-app-bootstrap',
          nomination_receipt_id: 'nom-dev26-boot-1',
          provider_assertion_receipt_id: synthToken('bot-900001-primary'),
        },
      },
      { includeCsrf: false, expectError: true },
    );
    assert(
      rawTokDeny.status === 403 && rawTokDeny.json?.code === 'BOT_TOKEN_NOT_OWNER_IDENTITY',
      `C03_BOT_TOKEN_IDENTITY expected 403 BOT_TOKEN_NOT_OWNER_IDENTITY, got ${rawTokDeny.status} ${rawTokDeny.json?.code}`,
    );

    // Register resource -> Verify control -> Encrypted Custody Intake -> Stage & Activate Binding
    const regProof = await mintDirectStepUpProof(ownerPage, alphaScope, 'CR-01.resource.register.v1');
    const regRes = await ownerPage.browserContractCall('CR-01.resource.register.v1', {
      request_id: randId('req'),
      idempotency_key: randId('idem'),
      expected_version: 1,
      scope: alphaScope,
      input: { community_id: 'comm-alpha', name: 'Alpha Closure Group', resource_type: 'GROUP', provider_chat_id: '-1002601001' },
      security_references: { proof_id: regProof },
    });
    assert(regRes.status === 200 && regRes.json?.result?.resource_id, `C03_RES_REG failed: ${regRes.status}`);
    const regResId = regRes.json.result.resource_id;

    const verProof = await mintDirectStepUpProof(ownerPage, alphaScope, 'CR-01.resource.control.verify.v1', regResId);
    const verRes = await ownerPage.browserContractCall('CR-01.resource.control.verify.v1', {
      request_id: randId('req'),
      idempotency_key: randId('idem'),
      expected_version: 1,
      scope: alphaScope,
      input: { resource_id: regResId, provider_chat_id: '-1002601001' },
      security_references: { proof_id: verProof },
    });
    assert(verRes.status === 200 && verRes.json?.result?.evidence_id, `C03_RES_VER failed: ${verRes.status}`);

    const custProof = await mintDirectStepUpProof(ownerPage, alphaScope, 'CR-01.custody.intake.v1', regResId);
    const custRes = await ownerPage.browserContractCall('CR-01.custody.intake.v1', {
      request_id: randId('req'),
      idempotency_key: randId('idem'),
      expected_version: 1,
      scope: alphaScope,
      input: {
        resource_id: regResId,
        intent_id: randId('ci'),
        control_evidence_id: verRes.json.result.evidence_id,
        expected_binding_version: 1,
        token: synthToken('bot-900001-primary'),
        purpose: 'STAGE',
        binding_id: 'bind-alpha-closure',
        expected_credential_epoch: 1,
      },
      security_references: { proof_id: custProof },
    });
    assert(custRes.status === 200 && custRes.json?.result?.custody_receipt_id, `C03_CUSTODY failed: ${custRes.status}`);

    const stageProof = await mintDirectStepUpProof(ownerPage, alphaScope, 'CR-01.binding.stage.v1');
    const stageRes = await ownerPage.browserContractCall('CR-01.binding.stage.v1', {
      request_id: randId('req'),
      idempotency_key: randId('idem'),
      expected_version: 1,
      scope: alphaScope,
      input: { resource_id: regResId, custody_receipt_id: custRes.json.result.custody_receipt_id },
      security_references: { proof_id: stageProof },
    });
    assert(stageRes.status === 200 && stageRes.json?.result?.binding_id, `C03_STAGE failed: ${stageRes.status}`);
    activeBindingId = stageRes.json.result.binding_id;

    const actProof = await mintDirectStepUpProof(ownerPage, alphaScope, 'CR-01.binding.activate.v1', activeBindingId);
    const actRes = await ownerPage.browserContractCall('CR-01.binding.activate.v1', {
      request_id: randId('req'),
      idempotency_key: randId('idem'),
      expected_version: 1,
      scope: alphaScope,
      input: { binding_id: activeBindingId, verification_id: verRes.json.result.evidence_id, intent: 'BINDING' },
      security_references: { proof_id: actProof },
    });
    assert(actRes.status === 200 && actRes.json?.result?.state === 'ACTIVE', `C03_ACTIVATE failed: ${actRes.status}`);

    await ownerPage.clickWhenEnabled('[data-testid="nav-setup"]');
    await ownerPage.waitForSelector('[data-testid="setup-view"]');
    await ownerPage.clickWhenEnabled('[data-testid="setup-tab-binding"]');
    await ownerPage.waitForSelector(`[data-testid="binding-list"] [data-testid="binding-card-${activeBindingId}"]`);
    await ownerPage.scrollBelowHeader(`[data-testid="binding-card-${activeBindingId}"]`, { extraGap: 10 });
    await ownerPage.captureScreenshot('02_projects_team_bots.png', 320, 320);
    console.log('INT25_30_CRITERION_03=PASS');

    // C04: Forms & Onboarding (Published Form + Applicant Start/Submit on comm-alpha)
    setStep('C04_FORMS_ONBOARDING');
    await ownerPage.clickWhenEnabled('[data-testid="nav-forms"]');
    await ownerPage.waitForSelector('[data-testid="form-config-view"]');
    const fProj = await ownerPage.browserContractCall(
      'CR-04.onboarding.projection.v1',
      { request_id: randId('req'), scope: alphaScope, input: { community_id: 'comm-alpha', view: 'EDITOR' } },
      { includeCsrf: false },
    );
    assert(fProj.status === 200 && Boolean(fProj.json?.result), `C04_FORM_PROJ failed: ${fProj.status}`);

    const appSubPage = await browser.newIsolatedPage(opts.baseUrl, opts.screenshotDir, { width: 390, height: 844 }, capturedHashes);
    try {
      await appSubPage.loginPersona('applicant', 'home-applicant');
      await appSubPage.clickWhenEnabled('[data-testid="nav-community"]');
      await appSubPage.waitForSelector('[data-testid="onb-ws-community-select"]');
      await appSubPage.selectOptionWhenPresent('[data-testid="onb-ws-community-select"]', 'comm-alpha');

      const st = await appSubPage.browserContractCall('CR-04.onboarding.start.v1', {
        request_id: randId('req'),
        idempotency_key: randId('idem'),
        expected_version: 1,
        scope: alphaScope,
        input: { community_id: 'comm-alpha' },
      });
      assert(st.status === 200 && st.json?.result?.submission_id, `C04_ONB_START failed: ${st.status}`);
      applicantSubId = st.json.result.submission_id;

      const fRead = await appSubPage.browserContractCall(
        'CR-04.form.read.v1',
        { request_id: randId('req'), scope: alphaScope, input: { submission_id: applicantSubId } },
        { includeCsrf: false },
      );
      assert(fRead.status === 200 && Boolean(fRead.json?.result?.form_id), `C04_FORM_READ failed: ${fRead.status}`);

      const sub = await appSubPage.browserContractCall('CR-05.source.submit.v1', {
        request_id: randId('req'),
        idempotency_key: randId('idem'),
        expected_version: Number(st.json.result.version || 1),
        scope: alphaScope,
        input: {
          submission_id: applicantSubId,
          form_version: Number(st.json.result.form_version || 1),
          answer: { choice_id: 'ch-telegram-channel' },
          rules_version: 1,
          accepted_rules: true,
        },
      });
      assert(sub.status === 200 && sub.json?.result?.state === 'SUBMITTED', `C04_SUBMIT failed: ${sub.status}`);

      await appSubPage.clickWhenEnabled('[data-testid="onb-ws-step-status"]');
      await appSubPage.waitForCondition(
        `!document.querySelector('[data-testid="onb-status-loading"]') && Boolean(document.querySelector('[data-testid="onb-status-submission-badge"]'))`,
        'applicant submitted status',
      );
      await appSubPage.scrollBelowHeader('[data-testid="onb-status-submission-badge"]', { extraGap: 10 });
      await appSubPage.captureScreenshot('03_forms_onboarding.png', 320, 320);
      await appSubPage.assertCleanRuntime('C04_APPLICANT');
    } finally {
      await appSubPage.close();
    }
    console.log('INT25_30_CRITERION_04=PASS');

    // C05: Traffic Attribution & Analytics (Owner source.read PII 403 + analytics 200; Applicant source.read 200 + analytics 403)
    setStep('C05_ATTRIBUTION_ANALYTICS');
    const ownerSrcDeny = await ownerPage.browserContractCall(
      'CR-05.source.read.v1',
      { request_id: randId('req'), scope: alphaScope, input: { submission_id: applicantSubId } },
      { includeCsrf: false, expectError: true },
    );
    assert(ownerSrcDeny.status === 403, `C05_OWNER_SRC_DENY expected 403, got ${ownerSrcDeny.status}`);

    const anRead = await ownerPage.browserContractCall(
      'CR-05.analytics.read.v1',
      {
        request_id: randId('req'),
        scope: { kind: 'TENANT', tenant_id: 'proj-alpha', resource_id: 'comm-alpha' },
        input: { from: '2026-01-01T00:00:00Z', to: '2028-01-01T00:00:00Z', as_of: '2028-01-01T00:00:00Z', page: { limit: 10 } },
      },
      { includeCsrf: false },
    );
    assert(anRead.status === 200 && anRead.json?.result, `C05_AN_READ failed: ${anRead.status}`);

    await ownerPage.clickWhenEnabled('[data-testid="nav-analytics"]');
    await ownerPage.waitForSelector('[data-testid="analytics-view"]');
    await ownerPage.waitForCondition(`!document.querySelector('[data-testid="state-loading"]')`, 'analytics settled');
    await ownerPage.scrollBelowHeader('[data-testid="analytics-view"]', { extraGap: 8 });
    await ownerPage.captureScreenshot('04_attribution_analytics.png', 320, 320);

    const appAnDeny = await browser.newIsolatedPage(opts.baseUrl, opts.screenshotDir, { width: 390, height: 844 }, capturedHashes);
    try {
      await appAnDeny.loginSyntheticApi('applicant');
      const srcRead = await appAnDeny.browserContractCall(
        'CR-05.source.read.v1',
        { request_id: randId('req'), scope: alphaScope, input: { submission_id: applicantSubId } },
        { includeCsrf: false },
      );
      assert(
        srcRead.status === 200 && srcRead.json?.result?.answer?.choice_id === 'ch-telegram-channel',
        `C05_SRC_READ failed: ${srcRead.status}`,
      );
      const deny = await appAnDeny.browserContractCall(
        'CR-05.analytics.read.v1',
        {
          request_id: randId('req'),
          scope: { kind: 'TENANT', tenant_id: 'proj-alpha', resource_id: 'comm-alpha' },
          input: { from: '2026-01-01T00:00:00Z', to: '2028-01-01T00:00:00Z', as_of: '2028-01-01T00:00:00Z', page: { limit: 5 } },
        },
        { includeCsrf: false, expectError: true },
      );
      assert(deny.status === 403, `C05_APP_DENY expected 403, got ${deny.status}`);
    } finally {
      await appAnDeny.close();
    }
    console.log('INT25_30_CRITERION_05=PASS');

    // C06: STRICT/FLEXIBLE EntryPolicy + BasicGroup 409 STRICT_ENTRY_UNSUPPORTED
    setStep('C06_ENTRY_POLICIES');
    await ownerPage.clickWhenEnabled('[data-testid="nav-entry-control"]');
    await ownerPage.waitEntrySettled('entry-panel-policy');
    const mode0 = await ownerPage.textOf('[data-testid="entry-policy-mode-badge"]');
    assert(Boolean(mode0 && mode0.includes('STRICT')), `C06 expected STRICT, got ${mode0}`);

    // Issue STRICT join request while res-alpha-1 is STRICT (for C07 guard query expiry check)
    const joinReq = await postEntryEvent(opts.baseUrl, adapterToken, {
      kind: 'CHAT_JOIN_REQUEST',
      resource_id: 'res-alpha-1',
      community_id: 'comm-alpha',
      subject_id: 'subj-dev25-applicant',
      via_managed_route: true,
      submission_id: applicantSubId,
    });
    assert(joinReq.status === 200 && joinReq.json?.result?.guard_query_id, `C06_JOIN_REQ failed: ${joinReq.status}`);
    strictGuardQueryId = joinReq.json.result.guard_query_id;

    // BasicGroup STRICT rejected 409 STRICT_ENTRY_UNSUPPORTED
    await ownerPage.selectOptionWhenPresent('[data-testid="entry-resource-select"]', 'res-alpha-basic');
    await ownerPage.waitEntrySettled('entry-panel-policy');
    await ownerPage.selectOptionWhenPresent('[data-testid="entry-mode-select"]', 'STRICT');
    ownerPage.allowExpectedNetworkErrors = true;
    try {
      await ownerPage.clickWhenEnabled('[data-testid="entry-policy-save-btn"]');
      await ownerPage.waitForSelector('[data-testid="entry-policy-error-banner"]');
    } finally {
      ownerPage.allowExpectedNetworkErrors = false;
    }

    // Switch res-alpha-1 to FLEXIBLE via Step-Up & verify frozen STRICT episode preserved
    await ownerPage.selectOptionWhenPresent('[data-testid="entry-resource-select"]', 'res-alpha-1');
    await ownerPage.waitEntrySettled('entry-panel-policy');
    await ownerPage.selectOptionWhenPresent('[data-testid="entry-mode-select"]', 'FLEXIBLE');
    await ownerPage.completeStepUp('entry-policy-stepup');
    await ownerPage.clickWhenEnabled('[data-testid="entry-policy-save-btn"]');
    await ownerPage.waitForSelector('[data-testid="entry-policy-saved-banner"]');
    await ownerPage.waitEntrySettled('entry-panel-policy');
    const frozenMode = await ownerPage.textOf('[data-testid="entry-frozen-mode-badge"]');
    assert(Boolean(frozenMode && frozenMode.includes('STRICT')), `C06 frozen mode drifted: ${frozenMode}`);
    await ownerPage.scrollBelowHeader('[data-testid="entry-panel-policy"]', { extraGap: 10 });
    await ownerPage.captureScreenshot('05_entry_policies.png', 320, 320);
    console.log('INT25_30_CRITERION_06=PASS');

    // C07: Guard Query Expiry (form preserved), Flexible Restriction + Manual Sanction Preserved, Reminder & Op Read
    setStep('C07_GUARD_FALLBACK');
    await ownerPage.clickWhenEnabled('[data-testid="entry-tab-flexible"]');
    await ownerPage.waitEntrySettled('entry-panel-flexible');

    await ownerPage.selectOptionWhenPresent('[data-testid="restriction-cause-select"]', 'ONBOARDING');
    await ownerPage.clickWhenEnabled('[data-testid="restriction-apply-btn"]');
    await ownerPage.waitForCondition(
      `Boolean(document.querySelector('[data-testid="restriction-item"][data-restriction-cause="ONBOARDING"][data-restriction-state="IN_FORCE"]'))`,
      'ONBOARDING restriction applied',
    );
    await ownerPage.selectOptionWhenPresent('[data-testid="restriction-cause-select"]', 'MANUAL');
    await ownerPage.clickWhenEnabled('[data-testid="restriction-apply-btn"]');
    await ownerPage.waitForCondition(
      `Boolean(document.querySelector('[data-testid="restriction-item"][data-restriction-cause="MANUAL"][data-restriction-state="IN_FORCE"]'))`,
      'MANUAL sanction applied',
    );
    await ownerPage.clickWhenEnabled('[data-testid="flexible-complete-btn"]');
    await ownerPage.waitForSelector('[data-testid="flexible-complete-banner"]');
    await ownerPage.waitForCondition(
      `Boolean(document.querySelector('[data-testid="restriction-item"][data-restriction-cause="ONBOARDING"][data-restriction-state="LIFTED"]') && document.querySelector('[data-testid="restriction-item"][data-restriction-cause="MANUAL"][data-restriction-state="IN_FORCE"]'))`,
      'ONBOARDING lifted and MANUAL preserved',
    );

    const expQ = await postEntryEvent(opts.baseUrl, adapterToken, { kind: 'GUARD_QUERY_EXPIRE', query_id: strictGuardQueryId });
    assert(expQ.status === 200, `C07_EXPIRE_Q failed: ${expQ.status}`);

    // Schedule reminder + tick -> verify CR-10.operation.read.v1
    const eProj = await ownerPage.browserContractCall(
      'CR-04.entry.projection.v1',
      { request_id: randId('req'), scope: alphaPrimaryScope, input: { resource_id: 'res-alpha-1', view: 'ADMIN' } },
      { includeCsrf: false },
    );
    const polVer = Number(eProj.json?.result?.policy?.version || 1);
    const nowSec = Math.floor(Date.now() / 1000);
    const schRem = await ownerPage.browserContractCall('CR-04.entry.action.v1', {
      request_id: randId('req'),
      idempotency_key: randId('idem'),
      expected_version: polVer,
      scope: alphaPrimaryScope,
      input: {
        intent: 'SCHEDULE_REMINDER',
        resource_id: 'res-alpha-1',
        community_id: 'comm-alpha',
        subject_id: 'sub-applicant-2',
        notice_kind: 'ONB_REM',
        first_received_at_secs: nowSec - 3700,
        episode_expiry_secs: nowSec + 604800,
        dm_available: true,
      },
    });
    assert(schRem.status === 200 && schRem.json?.result?.reminder_id, `C07_REM_SCHED failed: ${schRem.status}`);
    const tickRem = await postEntryEvent(opts.baseUrl, adapterToken, {
      kind: 'REMINDER_TICK',
      resource_id: 'res-alpha-1',
      subject_id: 'sub-applicant-2',
      now_secs: nowSec - 30,
      simulate_unknown_delivery: false,
      dm_available: true,
    });
    assert(tickRem.status === 200 && tickRem.json?.result?.operation_ids?.length === 1, `C07_REM_TICK failed: ${tickRem.status}`);
    reminderOpId = tickRem.json.result.operation_ids[0];
    const remOpRead = await ownerPage.browserContractCall(
      'CR-10.operation.read.v1',
      { request_id: randId('req'), scope: alphaPrimaryScope, input: { operation_id: reminderOpId } },
      { includeCsrf: false },
    );
    assert(remOpRead.status === 200 && remOpRead.json?.result?.operation_id === reminderOpId, `C07_OP_READ failed: ${remOpRead.status}`);

    await ownerPage.clickWhenEnabled('[data-testid="entry-tab-guard"]');
    await ownerPage.waitEntrySettled('entry-panel-guard');
    await ownerPage.clickWhenEnabled('[data-testid="entry-refresh-btn"]');
    await ownerPage.waitEntrySettled('entry-panel-guard');
    await ownerPage.waitForSelector('[data-testid="guard-query-expired-banner"]');
    await ownerPage.scrollBelowHeader('[data-testid="guard-query-expired-banner"]', { extraGap: 12 });
    await ownerPage.captureScreenshot('06_guard_fallback.png', 320, 320);
    console.log('INT25_30_CRITERION_07=PASS');

    // C08 & C09 (Part 1 — Moderator Queue, Detail, Approve, CAS 409, Decline, Override Deny)
    setStep('C08_DECISION_QUEUE');
    const modPage = await browser.newIsolatedPage(opts.baseUrl, opts.screenshotDir, { width: 390, height: 844 }, capturedHashes);
    try {
      await modPage.loginPersona('moderator', 'home-moderator');
      await modPage.clickWhenEnabled('[data-testid="nav-queue"]');
      await modPage.waitQueueSettled();

      const qProj = await modPage.browserContractCall(
        'CR-06.access.projection.v1',
        { request_id: randId('req'), scope: alphaScope, input: { view: 'QUEUE', state_filter: 'PENDING' } },
        { includeCsrf: false },
      );
      const appItem = (qProj.json?.result?.items || []).find(
        (it) => it.subject_id === 'subj-dev25-applicant' && it.submission_id === applicantSubId && it.state === 'PENDING',
      );
      assert(Boolean(appItem), `C08_ENQUEUE_MISSING sub=${applicantSubId}`);
      applicantReqId = appItem.request_id;

      await modPage.clickWhenEnabled('[data-testid="queue-filter-pending"]');
      await modPage.waitQueueSettled();
      await modPage.clickWhenEnabled('[data-testid="queue-filter-all"]');
      await modPage.waitQueueSettled();
      await modPage.clickWhenEnabled(`[data-testid="queue-open-${SEEDED_ALPHA_REQ_ID}"]`);
      await modPage.waitForSelector('[data-testid="queue-detail-card"]');
      await modPage.waitForSelector('[data-testid="queue-axis-decision"]');
      await modPage.waitForSelector('[data-testid="queue-axis-operation"]');
      await modPage.waitForSelector('[data-testid="queue-axis-telegram"]');
      await modPage.scrollBelowHeader('[data-testid="queue-detail-card"]', { extraGap: 10 });
      await modPage.captureScreenshot('07_decision_queue.png', 320, 320);
      console.log('INT25_30_CRITERION_08=PASS');

      // C09: Approve areq-dev30-alpha-1 + CAS 409 + Decline applicantReqId
      setStep('C09_DECIDE_OVERRIDE_STATUS');
      await modPage.clickWhenEnabled('[data-testid="queue-approve-open"]');
      await modPage.fillTextField('[data-testid="queue-approve-reason"]', APPROVE_REASON);
      await modPage.clickWhenEnabled('[data-testid="queue-approve-confirm"]');
      await modPage.waitForSelector('[data-testid="queue-action-success"]');
      await modPage.waitForSelector('[data-testid="queue-approved-not-present-note"]');

      await modPage.clickWhenEnabled(`[data-testid="queue-open-${applicantReqId}"]`);
      await modPage.waitForSelector('[data-testid="queue-decline-open"]');
      const stale = await modPage.browserContractCall(
        'CR-07.request.decide.v1',
        {
          request_id: randId('req'),
          scope: alphaPrimaryScope,
          input: { request_id: applicantReqId, decision: 'DECLINE', reason: DECLINE_REASON },
          idempotency_key: randId('idem'),
          expected_version: 99,
        },
        { expectError: true },
      );
      assert(stale.status === 409 && stale.json?.code === 'VERSION_CONFLICT', `C09_CAS expected 409, got ${stale.status}`);

      await modPage.clickWhenEnabled('[data-testid="queue-decline-open"]');
      await modPage.fillTextField('[data-testid="queue-decline-reason"]', DECLINE_REASON);
      await modPage.clickWhenEnabled('[data-testid="queue-decline-confirm"]');
      await modPage.waitForSelector('[data-testid="queue-action-success"]');
      assert(!(await modPage.evalJs(`Boolean(document.querySelector('[data-testid="queue-override-panel"]'))`)), 'C09_MOD_OVERRIDE_VISIBLE');
      const modOvDeny = await modPage.browserContractCall(
        'CR-07.request.override.v1',
        {
          request_id: randId('req'),
          scope: alphaPrimaryScope,
          input: { request_id: applicantReqId, decision: 'APPROVE', reason: 'Unauthorized' },
          idempotency_key: randId('idem'),
          expected_version: 2,
        },
        { expectError: true },
      );
      assert(modOvDeny.status === 403, `C09_MOD_OVERRIDE expected 403, got ${modOvDeny.status}`);
      await modPage.assertCleanRuntime('C08_09_MOD');
    } finally {
      await modPage.close();
    }

    // C09 (Part 2 — Owner Override -> immutable history >= 3)
    await ownerPage.clickWhenEnabled('[data-testid="nav-queue"]');
    await ownerPage.waitQueueSettled();
    await ownerPage.clickWhenEnabled(`[data-testid="queue-open-${applicantReqId}"]`);
    await ownerPage.waitForSelector('[data-testid="queue-override-panel"]');
    await ownerPage.clickWhenEnabled('[data-testid="queue-override-target-approve"]');
    await ownerPage.fillTextField('[data-testid="queue-override-reason"]', OVERRIDE_REASON);
    await ownerPage.clickWhenEnabled('[data-testid="queue-override-confirm"]');
    await ownerPage.waitForSelector('[data-testid="queue-detail-overridden-badge"]');
    await ownerPage.waitForCondition(
      `document.querySelectorAll('[data-testid="queue-history-list"] > li').length >= 3`,
      'history >= 3 entries',
    );
    await ownerPage.assertCleanRuntime('C03_09_OWNER');
    await ownerPage.assertNoSecretLeaks('C03_09_OWNER');
  } finally {
    await ownerPage.close();
  }

  // C09 (Part 3 — Applicant Status after Owner Override, obsBadge NEVER PRESENT)
  const appStatusPage = await browser.newIsolatedPage(opts.baseUrl, opts.screenshotDir, { width: 390, height: 844 }, capturedHashes);
  try {
    await appStatusPage.loginPersona('applicant', 'home-applicant');
    await appStatusPage.clickWhenEnabled('[data-testid="nav-community"]');
    await appStatusPage.waitForSelector('[data-testid="onb-ws-community-select"]', 15_000);
    await appStatusPage.selectOptionWhenPresent('[data-testid="onb-ws-community-select"]', 'comm-alpha');
    await appStatusPage.waitForSelector('[data-testid="community-personal-decision-badge"]', 15_000);
    await appStatusPage.waitForSelector('[data-testid="community-view-decision-status-btn"]');

    await appStatusPage.clickWhenEnabled('[data-testid="community-view-decision-status-btn"]');
    await appStatusPage.waitForSelector('[data-testid="onboarding-workspace-view"]');
    await appStatusPage.clickWhenEnabled('[data-testid="onb-ws-step-status"]');
    await appStatusPage.waitForCondition(
      `!document.querySelector('[data-testid="onb-status-loading"]') && Boolean(document.querySelector('[data-testid="onb-status-decision-badge"]')) && Boolean(document.querySelector('[data-testid="onb-status-decision-reason"]'))`,
      'OnboardingStatusView loaded',
      15_000,
    );
    const decBadge = await appStatusPage.textOf('[data-testid="onb-status-decision-badge"]');
    const decReason = await appStatusPage.textOf('[data-testid="onb-status-decision-reason"]');
    const decNext = await appStatusPage.textOf('[data-testid="onb-status-decision-next-step"]');
    const obsBadge = await appStatusPage.textOf('[data-testid="onb-status-observation-badge"]');
    assert(Boolean(decBadge && /одобрена|Approved/i.test(decBadge) && /пересмотрено владельцем|Owner override/i.test(decBadge)), `C09_DEC_BADGE: ${decBadge}`);
    assert(Boolean(decReason && decReason.includes(OVERRIDE_REASON)), `C09_DEC_REASON: ${decReason}`);
    assert(Boolean(decNext && decNext.length > 10), `C09_DEC_NEXT: ${decNext}`);
    assert(Boolean(obsBadge && !/PRESENT|Подтверждено в чате/i.test(obsBadge)), `C09_OBS_PRESENT: ${obsBadge}`);

    await appStatusPage.scrollBelowHeader('[data-testid="onb-status-decision-badge"]', { extraGap: 12 });
    await appStatusPage.captureScreenshot('08_override_applicant_status.png', 320, 320);
    await appStatusPage.assertCleanRuntime('C09_APPLICANT_STATUS');
    await appStatusPage.assertNoSecretLeaks('C09_APPLICANT_STATUS');
    console.log('INT25_30_CRITERION_09=PASS');
  } finally {
    await appStatusPage.close();
  }

  fs.mkdirSync(path.dirname(opts.stateFile), { recursive: true });
  fs.writeFileSync(
    opts.stateFile,
    JSON.stringify({ activeBindingId, applicantSubId, applicantReqId, reminderOpId, capturedHashes }),
    { mode: 0o600 },
  );
}

// ============================================================================
// Phase 2: Core Instance #2 on Fresh Port After SIGTERM Restart (C10 + PNGs 09..10)
// ============================================================================

async function runPhase2(browser, opts) {
  setStep('C10_POST_RESTART_CLOSURE');
  assert(fs.existsSync(opts.stateFile), 'Phase 2 requires state file from Phase 1');
  const persisted = JSON.parse(fs.readFileSync(opts.stateFile, 'utf8'));
  const alphaScope = { kind: 'TENANT', tenant_id: 'proj-alpha' };
  const alphaPrimaryScope = { kind: 'TENANT', tenant_id: 'proj-alpha', resource_id: 'res-alpha-1' };
  const capturedHashes = { ...(persisted.capturedHashes || {}) };

  const owner2 = await browser.newIsolatedPage(opts.baseUrl, opts.screenshotDir, { width: 390, height: 844 }, capturedHashes);
  try {
    await owner2.loginPersona('owner', 'home-owner');

    // Cross-module post-restart readback: Setup Binding, Forms, Analytics, EntryControl, DecisionQueue
    const bList = await owner2.browserContractCall(
      'CR-01.binding.list.v1',
      { request_id: randId('req'), scope: alphaScope, input: {} },
      { includeCsrf: false },
    );
    assert(
      bList.status === 200 && (bList.json?.result?.items || []).some((b) => b.binding_id === persisted.activeBindingId && b.binding_state === 'ACTIVE'),
      `C10_BINDING_POST failed: ${bList.status}`,
    );

    const fPost = await owner2.browserContractCall(
      'CR-04.onboarding.projection.v1',
      { request_id: randId('req'), scope: alphaScope, input: { community_id: 'comm-alpha', view: 'EDITOR' } },
      { includeCsrf: false },
    );
    assert(fPost.status === 200 && Boolean(fPost.json?.result), `C10_FORM_POST failed: ${fPost.status}`);

    const anPost = await owner2.browserContractCall(
      'CR-05.analytics.read.v1',
      {
        request_id: randId('req'),
        scope: { kind: 'TENANT', tenant_id: 'proj-alpha', resource_id: 'comm-alpha' },
        input: { from: '2026-01-01T00:00:00Z', to: '2028-01-01T00:00:00Z', as_of: '2028-01-01T00:00:00Z', page: { limit: 10 } },
      },
      { includeCsrf: false },
    );
    assert(anPost.status === 200 && anPost.json?.result, `C10_ANALYTICS_POST failed: ${anPost.status}`);

    const ePost = await owner2.browserContractCall(
      'CR-04.entry.projection.v1',
      { request_id: randId('req'), scope: alphaPrimaryScope, input: { resource_id: 'res-alpha-1', view: 'ADMIN', subject_id: 'subj-dev25-applicant' } },
      { includeCsrf: false },
    );
    assert(
      ePost.status === 200
        && ePost.json?.result?.policy?.mode === 'FLEXIBLE'
        && (ePost.json?.result?.restrictions || []).some((r) => r.cause === 'MANUAL' && r.state === 'IN_FORCE')
        && (ePost.json?.result?.restrictions || []).some((r) => r.cause === 'ONBOARDING' && r.state === 'LIFTED'),
      `C10_ENTRY_POST mismatch: ${JSON.stringify(ePost.json?.result?.policy)}`,
    );

    const qPost = await owner2.browserContractCall(
      'CR-06.access.projection.v1',
      { request_id: randId('req'), scope: alphaPrimaryScope, input: { view: 'DETAIL', resource_id: 'res-alpha-1', access_request_id: persisted.applicantReqId } },
      { includeCsrf: false },
    );
    const sel = qPost.json?.result?.selected;
    assert(
      qPost.status === 200
        && sel?.state === 'APPROVED'
        && sel?.overridden === true
        && Number(sel?.version) >= 3
        && sel?.telegram_observation !== 'PRESENT'
        && Array.isArray(sel?.history) && sel.history.length >= 3,
      `C10_QUEUE_POST mismatch: ${JSON.stringify(sel)}`,
    );

    // Applicant post-restart readback
    const app2 = await browser.newIsolatedPage(opts.baseUrl, opts.screenshotDir, { width: 390, height: 844 }, capturedHashes);
    try {
      await app2.loginSyntheticApi('applicant');
      const fAppPost = await app2.browserContractCall(
        'CR-04.form.read.v1',
        { request_id: randId('req'), scope: alphaScope, input: { submission_id: persisted.applicantSubId } },
        { includeCsrf: false },
      );
      assert(fAppPost.status === 200 && Boolean(fAppPost.json?.result?.form_id), `C10_APP_FORM_POST failed: ${fAppPost.status}`);
      const selfPost = await app2.browserContractCall(
        'CR-04.onboarding.projection.v1',
        { request_id: randId('req'), scope: alphaScope, input: { community_id: 'comm-alpha', view: 'SELF' } },
        { includeCsrf: false },
      );
      assert(
        selfPost.status === 200
          && selfPost.json?.result?.decision_state === 'APPROVED'
          && selfPost.json?.result?.decision_overridden === true
          && selfPost.json?.result?.self?.membership_observation !== 'PRESENT',
        `C10_SELF_POST mismatch: ${JSON.stringify(selfPost.json?.result)}`,
      );
    } finally {
      await app2.close();
    }

    // 09_post_restart_persistence.png at 390x844
    await owner2.clickWhenEnabled('[data-testid="nav-queue"]');
    await owner2.waitQueueSettled();
    await owner2.clickWhenEnabled(`[data-testid="queue-open-${persisted.applicantReqId}"]`);
    await owner2.waitForSelector('[data-testid="queue-detail-overridden-badge"]');
    await owner2.waitForSelector('[data-testid="queue-history-list"]');
    await owner2.assertNoHorizontalOverflow('C10_390PX');
    await owner2.scrollBelowHeader('[data-testid="queue-detail-card"]', { extraGap: 10 });
    await owner2.captureScreenshot('09_post_restart_persistence.png', 320, 320);

    // 10_desktop_overview.png at 1280x800 + Tab traversal + Offline banner check
    await owner2.setViewport(1280, 800);
    await sleep(150);
    await owner2.assertNoHorizontalOverflow('C10_DESKTOP');
    await owner2.evalJs(`document.body.focus()`);
    const focused = [];
    for (let i = 0; i < 6; i += 1) {
      await owner2.send('Input.dispatchKeyEvent', { type: 'keyDown', key: 'Tab', code: 'Tab', windowsVirtualKeyCode: 9 });
      await owner2.send('Input.dispatchKeyEvent', { type: 'keyUp', key: 'Tab', code: 'Tab', windowsVirtualKeyCode: 9 });
      const active = await owner2.evalJs(`document.activeElement?.getAttribute('data-testid') || document.activeElement?.tagName || ''`);
      if (active) focused.push(active);
    }
    assert(new Set(focused).size >= 2, `C10_TAB_FOCUS insufficient: ${JSON.stringify(focused)}`);
    await owner2.evalJs(`window.scrollTo(0, 0)`);
    await sleep(120);
    await owner2.captureScreenshot('10_desktop_overview.png', 1200, 600);

    // Offline banner verification
    owner2.allowExpectedNetworkErrors = true;
    try {
      await owner2.send('Network.emulateNetworkConditions', { offline: true, latency: 0, downloadThroughput: 0, uploadThroughput: 0 });
      await owner2.clickWhenEnabled('[data-testid="queue-refresh-btn"]');
      await owner2.waitForSelector('[data-testid="queue-offline-banner"]', 12_000);
    } finally {
      await owner2.send('Network.emulateNetworkConditions', { offline: false, latency: 0, downloadThroughput: -1, uploadThroughput: -1 });
      owner2.allowExpectedNetworkErrors = false;
    }

    await owner2.assertCleanRuntime('C10_OWNER');
    await owner2.assertNoSecretLeaks('C10_OWNER');
  } finally {
    await owner2.close();
  }

  for (const name of REQUIRED_SCREENSHOTS) {
    assert(Boolean(capturedHashes[name]), `C10_PNG_MISSING ${name}`);
    assert(fs.existsSync(path.join(opts.screenshotDir, name)), `C10_PNG_DISK ${name}`);
  }
  assert(new Set(Object.values(capturedHashes)).size === 10, 'C10_PNG_DISTINCT expected 10 distinct SHA-256 hashes');

  const matrix = {
    scenarios_passed: 10,
    restart_persisted: true,
    closure_ready: true,
    dev_range: 'DEV-25..DEV-30',
    scenarios: {
      c01_launch_csp_spa_vendor: true,
      c02_auth_session_roles_i18n: true,
      c03_projects_team_custody_binding_bot_token_reject: true,
      c04_forms_onboarding_submit: true,
      c05_attribution_analytics_rbac: true,
      c06_entry_policy_strict_flexible_basic_reject: true,
      c07_guard_expiry_flexible_sanction_reminder_op: true,
      c08_decision_queue_live_enqueue_three_axis: true,
      c09_approve_cas_decline_override_applicant_status: true,
      c10_post_restart_durability_desktop_tab_offline: true,
    },
  };
  console.log(`INT25_30_MATRIX_JSON=${JSON.stringify(matrix)}`);
  console.log('INT25_30_CRITERION_10=PASS');
  console.log('TELEGRAM_LIVE_GUI_NOT_RUN=true');
}

async function main() {
  const opts = parseArgs(process.argv);
  const adapterToken = readAdapterToken(opts.adapterSecretFile);
  const chromePath = findChromeBinary(opts.chromeBin);
  const debugPort = await allocateLoopbackPort();
  const userDataDir = path.join(
    path.dirname(opts.stateFile),
    `chrome-profile-int-p${opts.phase}-${crypto.randomBytes(4).toString('hex')}`,
  );
  fs.mkdirSync(userDataDir, { recursive: true, mode: 0o700 });

  const browser = new CdpBrowser(chromePath, debugPort, userDataDir);
  try {
    await browser.launch();
    if (opts.phase === 1) {
      await runPhase1(browser, opts, adapterToken);
    } else {
      await runPhase2(browser, opts);
    }
  } finally {
    await browser.close();
  }
}

main().catch((err) => {
  const msg = err instanceof Error ? err.message : String(err);
  console.error(`INT25_30_BROWSER_FAIL: ${currentStepTag}: ${msg}`);
  process.exit(1);
});
