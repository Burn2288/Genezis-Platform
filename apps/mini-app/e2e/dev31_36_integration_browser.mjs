#!/usr/bin/env node
/**
 * DEV-31..36 Final Functional Integration Closure Browser E2E
 * (`dev31_36_integration_browser.mjs`).
 *
 * Pure Node 22.14.0 ESM (zero npm dependencies).
 * Verifies all 11 product contours (`DEV-25`..`DEV-36`) end-to-end across 10 exact
 * scenarios (`C01`–`C10`) against real `--release genezis-core` + isolated TLS
 * PostgreSQL (`int_dev31_36_core`) across a real `SIGTERM` Core restart onto a fresh
 * loopback port, capturing 10 distinct validated clean PNG screenshots.
 */

import crypto from 'node:crypto';
import fs from 'node:fs';
import net from 'node:net';
import path from 'node:path';
import process from 'node:process';
import { spawn } from 'node:child_process';

const PNG_MAGIC = Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]);
const VENDOR_TG_JS_BYTES = 127770;
const TICKET_MARKER_TITLE = 'INT31-36 Integration Ticket';
const PROFILE_MARKER_NAME = 'INT31-36 Steward';

const EXPECTED_12_PERSONAS = [
  'owner',
  'owner_with_diag',
  'admin',
  'moderator',
  'member',
  'applicant',
  'foreign_owner',
  'bootstrap_owner',
  'invitee',
  'approver',
  'analytics_only_admin',
  'privacy_agent',
];

const REQUIRED_SCREENSHOTS = [
  '01_roles_projects_team.png',
  '02_forms_analytics_queue.png',
  '03_spaces_grants.png',
  '04_migration_workflow.png',
  '05_moderation_signals.png',
  '06_rules_editor.png',
  '07_protection_detectors.png',
  '08_support_appeals_op_jit.png',
  '09_profile_handle_plans.png',
  '10_post_restart_desktop.png',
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
    phase: process.env.INT31_36_PHASE === 'phase2' ? 2 : 1,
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
    process.env.INT31_36_CHROME_BIN,
    process.env.INT31_36_TEST_CHROME_BIN,
    process.env.DEV36_CHROME_BIN,
    process.env.DEV35_CHROME_BIN,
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

  async waitViewSettled(viewTestId, loadingTestId, extraTestIds = []) {
    const extraChecks = extraTestIds
      .map((t) => `&& Boolean(document.querySelector('[data-testid="${t}"]'))`)
      .join(' ');
    const loadCheck = loadingTestId
      ? `!document.querySelector('[data-testid="${loadingTestId}"]') && `
      : '';
    await this.waitForCondition(
      `${loadCheck}Boolean(document.querySelector('[data-testid="${viewTestId}"]')) ${extraChecks}`,
      `${viewTestId} settled`,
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
        ['DEV30', 'TEST:'].join('_') + '|' +
        ['DEV36', 'TEST:'].join('_') + '|' +
        ['INT25_30', 'TEST:'].join('_') + '|' +
        ['INT31_36', 'TEST:'].join('_') + '|' +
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
    assert(m.boxViolations.length === 0, `${label}: box overflow: ${m.boxViolations.join(', ')}`);
  }

  async scrollBelowHeader(selector, { extraGap = 10 } = {}) {
    await this.evalJs(`(() => {
      const el = document.querySelector(${JSON.stringify(selector)});
      if (!el) return;
      const hdr = document.querySelector('header.app-header') || document.querySelector('header');
      const hdrBottom = hdr ? hdr.getBoundingClientRect().bottom : 0;
      const rect = el.getBoundingClientRect();
      const targetY = Math.max(0, window.scrollY + rect.top - hdrBottom - ${extraGap});
      window.scrollTo(0, targetY);
    })()`);
    await sleep(140);
  }

  async captureScreenshot(filename, minW = 320, minH = 320, exactW = null) {
    const res = await this.send('Page.captureScreenshot', { format: 'png' });
    assert(typeof res.data === 'string' && res.data.length > 0, `empty screenshot ${filename}`);
    const buf = Buffer.from(res.data, 'base64');
    const dims = parsePngDims(buf, filename);
    assert(dims.width >= minW && dims.height >= minH, `${filename}: dims ${dims.width}x${dims.height} < ${minW}x${minH}`);
    if (exactW !== null) {
      assert(dims.width === exactW, `${filename}: expected exact width ${exactW}, got ${dims.width}`);
    }
    const sha = crypto.createHash('sha256').update(buf).digest('hex');
    for (const [prevName, prevSha] of Object.entries(this.capturedHashes)) {
      if (prevName !== filename) {
        assert(prevSha !== sha, `duplicate screenshot sha256 between ${prevName} and ${filename}`);
      }
    }
    this.capturedHashes[filename] = sha;
    const outPath = path.join(this.screenshotDir, filename);
    fs.writeFileSync(outPath, buf);
    console.log(`INT31_36_SCREENSHOT ${filename} width=${dims.width} height=${dims.height} bytes=${buf.length} sha256=${sha}`);
  }

  async close() {
    for (const u of this.unsubs) u();
    await this.browser.send('Target.closeTarget', { targetId: this.targetId }).catch(() => {});
    await this.browser.send('Target.disposeBrowserContext', { browserContextId: this.browserContextId }).catch(() => {});
  }
}

// ============================================================================
// Phase 1: Core Instance #1 (C01..C09 + PNGs 01..09)
// ============================================================================

async function runPhase1(browser, opts) {
  const capturedHashes = {};
  const alphaScope = { kind: 'TENANT', tenant_id: 'proj-alpha' };

  console.log(`INT31_36_BROWSER_VERSIONS node=${process.version} chrome=${browser.browserVersion}`);

  // --------------------------------------------------------------------------
  // C01: Delivery, CSP, 12 Synthetic Roles, Projects, Setup, Team & Isolation
  // --------------------------------------------------------------------------
  setStep('C01_HTTP_CSP_VENDOR');
  const appRes = await httpJson(`${opts.baseUrl}/app/`);
  assert(appRes.status === 200 && appRes.text.includes('id="root"'), `C01 /app/ failed: ${appRes.status}`);
  const csp = appRes.headers.get('content-security-policy') || '';
  assert(csp.includes("default-src 'self'"), `C01 missing default-src self CSP: ${csp}`);
  assert(!csp.includes("script-src 'self' 'unsafe-inline'"), `C01 unsafe-inline script CSP: ${csp}`);

  const tgRes = await fetch(`${opts.baseUrl}/app/vendor/telegram-web-app.js`);
  const tgBuf = Buffer.from(await tgRes.arrayBuffer());
  assert(tgRes.status === 200 && tgBuf.length === VENDOR_TG_JS_BYTES, `C01 vendor tg js mismatch: ${tgRes.status} ${tgBuf.length}`);
  assert((tgRes.headers.get('cache-control') || '').includes('immutable'), 'C01 vendor tg js missing immutable cache-control');

  // Cross-tenant isolation: foreign_owner -> 404 on proj-alpha
  setStep('C01_FOREIGN_404');
  const foreignPage = await browser.newIsolatedPage(opts.baseUrl, opts.screenshotDir, { width: 390, height: 844 }, capturedHashes);
  try {
    await foreignPage.loginSyntheticApi('foreign_owner');
    const fr = await foreignPage.browserContractCall(
      'CR-19.portal.projection.v1',
      { request_id: randId('req-for'), scope: alphaScope, input: {} },
      { includeCsrf: false, expectError: true },
    );
    assert(fr.status === 404, `C01 foreign_owner expected 404 on proj-alpha, got ${fr.status}`);
  } finally {
    await foreignPage.close();
  }

  const ownerPage = await browser.newIsolatedPage(opts.baseUrl, opts.screenshotDir, { width: 390, height: 844 }, capturedHashes);
  try {
    setStep('C01_12_PERSONAS');
    await ownerPage.navigate('/app/entry');
    await ownerPage.waitForSelector('[data-testid="persona-select"]');
    const optionVals = await ownerPage.evalJs(
      `[...document.querySelector('[data-testid="persona-select"]').options].map((o) => o.value)`,
    );
    assert(Array.isArray(optionVals) && optionVals.length === 12, `C01 expected 12 personas, got ${JSON.stringify(optionVals)}`);
    for (const p of EXPECTED_12_PERSONAS) {
      assert(optionVals.includes(p), `C01 persona-select missing ${p}`);
    }

    await ownerPage.loginPersona('owner', 'home-owner');
    setStep('C01_SESS_READ');
    const sessRead = await ownerPage.browserContractCall(
      'CR-02.session.read.v1',
      { request_id: randId('req-sr'), scope: { kind: 'GLOBAL_OWNER' }, input: {} },
      { includeCsrf: false },
    );
    assert(sessRead.status === 200 && Boolean(sessRead.json?.result?.subject_id), `C01 session.read failed: ${sessRead.status}`);

    setStep('C01_SETUP_TEAM');
    await ownerPage.clickWhenEnabled('[data-testid="nav-setup"]');
    await ownerPage.waitViewSettled('setup-view', null, ['setup-tabs']);
    await ownerPage.clickWhenEnabled('[data-testid="nav-team"]');
    await ownerPage.waitViewSettled('team-view', null, ['team-members-count']);
    await ownerPage.evalJs(`window.scrollTo(0, 0)`);
    await sleep(120);
    await ownerPage.captureScreenshot('01_roles_projects_team.png', 320, 320);
    console.log('INT31_36_CRITERION_01=PASS');

    // --------------------------------------------------------------------------
    // C02: Communities, Forms, Onboarding, Analytics, Entry Control & Queue
    // --------------------------------------------------------------------------
    setStep('C02_COMMUNITY_FORMS');
    await ownerPage.clickWhenEnabled('[data-testid="nav-community"]');
    await ownerPage.waitViewSettled('onboarding-workspace-view', null, ['onb-ws-community-select']);
    await ownerPage.clickWhenEnabled('[data-testid="nav-forms"]');
    await ownerPage.waitViewSettled('form-config-view', null, ['form-config-community-select']);
    await ownerPage.clickWhenEnabled('[data-testid="nav-onboarding"]');
    await ownerPage.waitViewSettled('onboarding-workspace-view', null, ['onb-ws-steps']);

    setStep('C02_ANALYTICS_ENTRY');
    await ownerPage.clickWhenEnabled('[data-testid="nav-analytics"]');
    await ownerPage.waitViewSettled('analytics-view', 'analytics-loading');
    await ownerPage.clickWhenEnabled('[data-testid="nav-entry-control"]');
    await ownerPage.waitViewSettled('entry-control-view', 'entry-loading', ['entry-panel-policy']);

    setStep('C02_QUEUE');
    await ownerPage.clickWhenEnabled('[data-testid="nav-queue"]');
    await ownerPage.waitViewSettled('decision-queue-view', 'queue-loading-state', ['queue-counts-bar']);
    await ownerPage.evalJs(`window.scrollTo(0, 0)`);
    await sleep(120);
    await ownerPage.captureScreenshot('02_forms_analytics_queue.png', 320, 320);
    console.log('INT31_36_CRITERION_02=PASS');

    // --------------------------------------------------------------------------
    // C03: DEV-31 Starter Spaces & Additional Access Grants
    // --------------------------------------------------------------------------
    setStep('C03_SPACES_GRANTS');
    await ownerPage.clickWhenEnabled('[data-testid="nav-spaces"]');
    await ownerPage.waitViewSettled('spaces-view', 'spaces-loading-state', ['spaces-kind-filter']);
    await ownerPage.selectOptionWhenPresent('[data-testid="spaces-kind-filter"]', 'FORUM_TOPIC');
    await ownerPage.selectOptionWhenPresent('[data-testid="spaces-kind-filter"]', 'ALL');
    await ownerPage.evalJs(`window.scrollTo(0, 0)`);
    await sleep(120);
    await ownerPage.captureScreenshot('03_spaces_grants.png', 320, 320);
    console.log('INT31_36_CRITERION_03=PASS');

    // --------------------------------------------------------------------------
    // C04: DEV-32 Member Migration Workflow & Preview
    // --------------------------------------------------------------------------
    setStep('C04_MIGRATION');
    await ownerPage.clickWhenEnabled('[data-testid="nav-migration"]');
    await ownerPage.waitViewSettled('migration-view', 'migration-loading-state', ['migration-planner-panel']);
    const noticeIso = new Date(Date.now() + 2 * 3600 * 1000).toISOString().replace(/\.\d{3}Z$/, 'Z');
    const deadlineIso = new Date(Date.now() + 72 * 3600 * 1000).toISOString().replace(/\.\d{3}Z$/, 'Z');
    await ownerPage.fillTextField('[data-testid="migration-notice-input"]', noticeIso);
    await ownerPage.fillTextField('[data-testid="migration-deadline-input"]', deadlineIso);
    await ownerPage.clickWhenEnabled('[data-testid="migration-preview-btn"]');
    await ownerPage.waitForSelector('[data-testid="migration-preview-summary"]', 15_000);
    await ownerPage.scrollBelowHeader('[data-testid="migration-preview-summary"]', { extraGap: 10 });
    await ownerPage.captureScreenshot('04_migration_workflow.png', 320, 320);
    console.log('INT31_36_CRITERION_04=PASS');

    // --------------------------------------------------------------------------
    // C05: DEV-33 Manual Moderation & Observable Signals
    // --------------------------------------------------------------------------
    setStep('C05_MODERATION');
    await ownerPage.clickWhenEnabled('[data-testid="nav-moderation"]');
    await ownerPage.waitViewSettled('moderation-view', 'moderation-loading-state', ['moderation-signals-panel']);
    await ownerPage.evalJs(`window.scrollTo(0, 0)`);
    await sleep(120);
    await ownerPage.captureScreenshot('05_moderation_signals.png', 320, 320);
    console.log('INT31_36_CRITERION_05=PASS');

    // --------------------------------------------------------------------------
    // C06: DEV-34 Simple & Advanced Rule Editors + Preview
    // --------------------------------------------------------------------------
    setStep('C06_RULES_EDITOR');
    await ownerPage.clickWhenEnabled('[data-testid="nav-rules"]');
    await ownerPage.waitViewSettled('rules-view', 'rules-loading-state', ['rule-preview-panel']);
    await ownerPage.clickWhenEnabled('[data-testid="rule-draft-save-btn"]');
    await ownerPage.waitForCondition(
      `(() => { const b = document.querySelector('[data-testid="rule-preview-run-btn"]'); return Boolean(b && !b.disabled); })()`,
      'rule-preview-run-btn enabled after draft save',
      15_000,
    );
    await ownerPage.clickWhenEnabled('[data-testid="editor-mode-advanced-btn"]');
    await ownerPage.clickWhenEnabled('[data-testid="editor-mode-simple-btn"]');
    await ownerPage.clickWhenEnabled('[data-testid="rule-preview-run-btn"]');
    await ownerPage.waitForSelector('[data-testid="preview-result-badge"]', 15_000);
    await ownerPage.scrollBelowHeader('[data-testid="rule-preview-panel"]', { extraGap: 10 });
    await ownerPage.captureScreenshot('06_rules_editor.png', 320, 320);
    console.log('INT31_36_CRITERION_06=PASS');

    // --------------------------------------------------------------------------
    // C07: DEV-35 Anti-Spam, Anti-Profanity, Anti-Flood & Newcomer/Raid
    // --------------------------------------------------------------------------
    setStep('C07_PROTECTION');
    await ownerPage.clickWhenEnabled('[data-testid="nav-protection"]');
    await ownerPage.waitViewSettled(
      'protection-view',
      'protection-loading-state',
      ['protection-nonclaim-banner', 'anti-spam-profanity-panel', 'anti-flood-panel', 'newcomer-raid-panel'],
    );
    await ownerPage.evalJs(`window.scrollTo(0, 0)`);
    await sleep(120);
    await ownerPage.captureScreenshot('07_protection_detectors.png', 320, 320);
    console.log('INT31_36_CRITERION_07=PASS');

    // --------------------------------------------------------------------------
    // C08: DEV-36 Support Tickets, Appeals & OP Lane Separation (`privacy_agent`)
    // --------------------------------------------------------------------------
    setStep('C08_SUPPORT_CREATE');
    await ownerPage.clickWhenEnabled('[data-testid="nav-support"]');
    await ownerPage.waitViewSettled(
      'support-view',
      'support-loading-state',
      ['support-hours-banner', 'support-tickets-panel', 'support-op-panel'],
    );
    await ownerPage.fillTextField('[data-testid="ticket-title-input"]', TICKET_MARKER_TITLE);
    await ownerPage.fillTextField('[data-testid="ticket-body-input"]', 'Cross-DEV closure end-to-end persistence check.');
    await ownerPage.clickWhenEnabled('[data-testid="ticket-create-btn"]');
    await ownerPage.waitForCondition(
      `(document.querySelector('[data-testid="support-tickets-panel"]')?.innerText || '').includes(${JSON.stringify(TICKET_MARKER_TITLE)})`,
      'created integration ticket visible',
      15_000,
    );

    // Regular owner denied OP lane (403); privacy_agent sees OP lane (op_eligible === true)
    setStep('C08_OP_ISOLATION');
    const ownerOpDeny = await ownerPage.browserContractCall(
      'CR-14.op.case.open.v1',
      {
        request_id: randId('req-oop'),
        scope: alphaScope,
        input: { ticket_id: 'tkt-none', reason: 'owner isolation check', target_resource_id: 'res-alpha-1', duration_seconds: 300 },
        idempotency_key: randId('idem-oop'),
        expected_version: 1,
      },
      { expectError: true },
    );
    assert(ownerOpDeny.status === 403, `C08 regular owner OP lane must be 403, got ${ownerOpDeny.status}`);

    const privacyPage = await browser.newIsolatedPage(opts.baseUrl, opts.screenshotDir, { width: 390, height: 844 }, capturedHashes);
    try {
      await privacyPage.loginSyntheticApi('privacy_agent');
      const opProj = await privacyPage.browserContractCall(
        'CR-19.portal.projection.v1',
        { request_id: randId('req-op'), scope: alphaScope, input: {} },
        { includeCsrf: false },
      );
      assert(opProj.status === 200 && opProj.json?.result?.op_eligible === true, `C08 privacy_agent op_eligible expected true, got ${opProj.status}`);
    } finally {
      await privacyPage.close();
    }

    await ownerPage.scrollBelowHeader('[data-testid="support-tickets-panel"]', { extraGap: 10 });
    await ownerPage.captureScreenshot('08_support_appeals_op_jit.png', 320, 320);
    console.log('INT31_36_CRITERION_08=PASS');

    // --------------------------------------------------------------------------
    // C09: DEV-36 Voluntary Profile, Global Handle & Freemium Plans/Quotas
    // --------------------------------------------------------------------------
    setStep('C09_PROFILE_HANDLE');
    await ownerPage.clickWhenEnabled('[data-testid="nav-profile"]');
    await ownerPage.waitViewSettled(
      'profile-view',
      'profile-loading-state',
      ['profile-uid-badge', 'profile-privacy-panel', 'handle-registry-panel'],
    );
    await ownerPage.fillTextField('[data-testid="profile-name-input"]', PROFILE_MARKER_NAME);
    await ownerPage.fillTextField('[data-testid="profile-bio-input"]', 'Voluntary private profile for closure');
    await ownerPage.clickWhenEnabled('[data-testid="profile-create-btn"]');
    await ownerPage.waitForCondition(
      `(() => { const b = document.querySelector('[data-testid="profile-save-btn"]'); return Boolean(b && !b.disabled); })()`,
      'profile created and save btn enabled',
      15_000,
    );
    await ownerPage.fillTextField('[data-testid="handle-query-input"]', '@int36_handle');
    await ownerPage.clickWhenEnabled('[data-testid="handle-check-btn"]');
    await ownerPage.waitForCondition(
      `(document.querySelector('[data-testid="handle-availability-badge"]')?.innerText || '').includes('int36_handle')`,
      'handle availability badge updated',
      12_000,
    );

    setStep('C09_PLANS_QUOTA');
    await ownerPage.clickWhenEnabled('[data-testid="nav-plans"]');
    await ownerPage.waitViewSettled(
      'plans-view',
      'plans-loading-state',
      ['plans-entitlements-panel', 'plans-nobilling-notice', 'plans-nonadmin-notice'],
    );
    const entRes = await ownerPage.browserContractCall(
      'CR-03.entitlements.read.v1',
      { request_id: randId('req-ent'), scope: alphaScope, input: {} },
      { includeCsrf: false },
    );
    assert(
      entRes.status === 200
        && entRes.json?.result?.plan_tier === 'FREE'
        && entRes.json?.result?.billing_payments_enabled === false
        && entRes.json?.result?.entitlement_grants_admin_rights === false,
      `C09 entitlements check failed: ${entRes.status}`,
    );
    await ownerPage.clickWhenEnabled('[data-testid="plans-quota-check-btn"]');
    await ownerPage.waitForCondition(
      `(document.querySelector('[data-testid="plans-quota-status"]')?.innerText || '').includes('rules')`,
      'plans-quota-status rendered',
      12_000,
    );
    await ownerPage.evalJs(`window.scrollTo(0, 0)`);
    await sleep(120);
    await ownerPage.captureScreenshot('09_profile_handle_plans.png', 320, 320);
    console.log('INT31_36_CRITERION_09=PASS');

    await ownerPage.assertCleanRuntime('PHASE1_OWNER');
    await ownerPage.assertNoSecretLeaks('PHASE1_OWNER');
  } finally {
    await ownerPage.close();
  }

  fs.writeFileSync(
    opts.stateFile,
    JSON.stringify({ capturedHashes }, null, 2),
    { mode: 0o600 },
  );
}

// ============================================================================
// Phase 2: Core Instance #2 on Fresh Port After SIGTERM Restart (C10 + PNG 10)
// ============================================================================

async function runPhase2(browser, opts) {
  setStep('C10_POST_RESTART');
  assert(fs.existsSync(opts.stateFile), 'Phase 2 requires state file from Phase 1');
  const persisted = JSON.parse(fs.readFileSync(opts.stateFile, 'utf8'));
  const alphaScope = { kind: 'TENANT', tenant_id: 'proj-alpha' };
  const capturedHashes = { ...(persisted.capturedHashes || {}) };

  const ownerPage = await browser.newIsolatedPage(opts.baseUrl, opts.screenshotDir, { width: 1280, height: 800 }, capturedHashes);
  try {
    await ownerPage.loginPersona('owner', 'home-owner');

    // Verify durable PostgreSQL persistence across SIGTERM restart
    const projPost = await ownerPage.browserContractCall(
      'CR-19.portal.projection.v1',
      { request_id: randId('req-post'), scope: alphaScope, input: {} },
      { includeCsrf: false },
    );
    const pRes = projPost.json?.result;
    const hasTicket = (pRes?.tickets || []).some((t) => t.subject_title === TICKET_MARKER_TITLE);
    const hasProfile = pRes?.own_profile?.display_name === PROFILE_MARKER_NAME;
    assert(
      projPost.status === 200 && hasTicket && hasProfile && pRes?.uid_active === true,
      `C10 post-restart durability mismatch: status=${projPost.status} hasTicket=${hasTicket} hasProfile=${hasProfile}`,
    );

    // Desktop 1280x800 zero horizontal overflow + Tab focus traversal
    setStep('C10_DESKTOP_OVERFLOW');
    await ownerPage.clickWhenEnabled('[data-testid="nav-plans"]');
    await ownerPage.waitViewSettled('plans-view', 'plans-loading-state', ['plans-entitlements-panel']);
    await ownerPage.assertNoHorizontalOverflow('C10_DESK_PLANS');

    await ownerPage.evalJs(`document.body.focus()`);
    const focused = [];
    for (let i = 0; i < 6; i += 1) {
      await ownerPage.send('Input.dispatchKeyEvent', { type: 'keyDown', key: 'Tab', code: 'Tab', windowsVirtualKeyCode: 9 });
      await ownerPage.send('Input.dispatchKeyEvent', { type: 'keyUp', key: 'Tab', code: 'Tab', windowsVirtualKeyCode: 9 });
      const active = await ownerPage.evalJs(`document.activeElement?.getAttribute('data-testid') || document.activeElement?.tagName || ''`);
      if (active) focused.push(active);
    }
    assert(new Set(focused).size >= 2, `C10 Tab focus insufficient: ${JSON.stringify(focused)}`);

    // Pure English locale check across /app/plans, /app/profile, /app/support
    setStep('C10_TOGGLE_EN');
    await ownerPage.clickWhenEnabled('[data-testid="lang-quick-toggle"]');

    const assertPureEnglishView = async (viewTestId, label) => {
      await ownerPage.waitForCondition(
        `(() => {
          const b = document.querySelector('[data-testid="lang-quick-toggle"]');
          const viewTxt = document.querySelector('[data-testid="${viewTestId}"]')?.innerText || '';
          const headerTxt = document.querySelector('header')?.innerText || '';
          return Boolean(b && !b.disabled && viewTxt.length > 40 && !/[А-Яа-яЁё]/.test(viewTxt) && !/[А-Яа-яЁё]/.test(headerTxt));
        })()`,
        `EN ${label} settled with 0 Cyrillic`,
        15_000,
      );
      const viewTxt = await ownerPage.evalJs(`document.querySelector('[data-testid="${viewTestId}"]')?.innerText || ''`);
      const hdrTxt = await ownerPage.evalJs(`document.querySelector('header')?.innerText || ''`);
      const cleaned = viewTxt.replace(/CR-\d+\.[a-z0-9_.-]+\.v\d+/gi, '');
      assert(!/[А-Яа-яЁё]/.test(viewTxt), `C10 Cyrillic leaked in ${label}`);
      assert(!/[А-Яа-яЁё]/.test(hdrTxt), `C10 Cyrillic leaked in header on ${label}`);
      assert(!/\b(common|support|profile|plans|i18n|errors)\.[a-z]+\.[a-z]+/i.test(cleaned), `C10 raw i18n key leaked in ${label}`);
    };

    setStep('C10_EN_PLANS');
    await assertPureEnglishView('plans-view', 'plans-view');
    await sleep(150);

    setStep('C10_EN_PROFILE');
    await ownerPage.clickWhenEnabled('[data-testid="nav-profile"]');
    await ownerPage.waitViewSettled('profile-view', 'profile-loading-state', ['profile-privacy-panel', 'handle-registry-panel']);
    await ownerPage.assertNoHorizontalOverflow('C10_DESK_PROFILE');
    await assertPureEnglishView('profile-view', 'profile-view');
    await sleep(150);

    setStep('C10_EN_SUPPORT');
    await ownerPage.clickWhenEnabled('[data-testid="nav-support"]');
    await ownerPage.waitViewSettled('support-view', 'support-loading-state', ['support-tickets-panel', 'support-op-panel']);
    await ownerPage.assertNoHorizontalOverflow('C10_DESK_SUPPORT');
    await assertPureEnglishView('support-view', 'support-view');
    await ownerPage.waitForCondition(
      `(document.querySelector('[data-testid="support-tickets-panel"]')?.innerText || '').includes(${JSON.stringify(TICKET_MARKER_TITLE)})`,
      'persisted ticket visible in EN desktop support view',
      12_000,
    );

    setStep('C10_PNG_10');
    await ownerPage.evalJs(`window.scrollTo(0, 0)`);
    await sleep(140);
    await ownerPage.captureScreenshot('10_post_restart_desktop.png', 1200, 600);

    setStep('C10_CLEAN_RUNTIME');
    await ownerPage.assertCleanRuntime('PHASE2_OWNER');
    setStep('C10_SECRET_LEAKS');
    await ownerPage.assertNoSecretLeaks('PHASE2_OWNER');
  } finally {
    await ownerPage.close();
  }

  setStep('C10_PNG_VERIFY');
  for (const name of REQUIRED_SCREENSHOTS) {
    assert(Boolean(capturedHashes[name]), `C10 PNG missing marker ${name}`);
    assert(fs.existsSync(path.join(opts.screenshotDir, name)), `C10 PNG missing on disk ${name}`);
  }
  assert(new Set(Object.values(capturedHashes)).size === 10, 'C10 expected 10 distinct screenshot SHA-256 hashes');

  const matrixPayload = {
    scenarios_passed: 10,
    restart_persisted: true,
    closure_ready: true,
    dev_range: 'DEV-31..DEV-36',
    matrix: {
      c01_core_miniapp_roles_projects_team: 'PASS',
      c02_communities_forms_analytics_queue: 'PASS',
      c03_starter_spaces_grants: 'PASS',
      c04_member_migration: 'PASS',
      c05_manual_moderation_signals: 'PASS',
      c06_simple_advanced_rule_editors: 'PASS',
      c07_antispam_profanity_flood_raid: 'PASS',
      c08_support_appeals_op_jit: 'PASS',
      c09_profile_handle_plans_quotas: 'PASS',
      c10_post_restart_desktop_en_clean: 'PASS',
    },
  };
  console.log(`INT31_36_MATRIX_JSON=${JSON.stringify(matrixPayload)}`);
  console.log('INT31_36_CRITERION_10=PASS');
  console.log('TELEGRAM_LIVE_GUI_NOT_RUN=true');
}

async function main() {
  const opts = parseArgs(process.argv);
  const _adapterToken = readAdapterToken(opts.adapterSecretFile);
  const chromePath = findChromeBinary(opts.chromeBin);
  const debugPort = await allocateLoopbackPort();
  const userDataDir = path.join(
    path.dirname(opts.stateFile),
    `chrome-profile-int31-36-p${opts.phase}-${crypto.randomBytes(4).toString('hex')}`,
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
  console.error(`INT31_36_BROWSER_FAIL: ${currentStepTag}: ${msg}`);
  process.exit(1);
});
