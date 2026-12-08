#!/usr/bin/env node
/**
 * DEV-33 Combined Functional Moderation Browser E2E (`dev33_browser.mjs`).
 *
 * Pure Node 22.14.0 ESM (zero npm dependencies).
 * Exercises all 10 DEV-33 scenarios (`C01`–`C10`) and 3 features (`FC-MOD-MANUAL`,
 * `FC-MOD-EFFECTIVE`, `FC-MOD-SIGNALS`) against real `--release genezis-core` +
 * isolated TLS PostgreSQL across a real `SIGTERM` Core restart onto a fresh loopback
 * port, capturing 10 distinct validated clean PNG screenshots.
 */

import crypto from 'node:crypto';
import fs from 'node:fs';
import net from 'node:net';
import path from 'node:path';
import process from 'node:process';
import { spawn } from 'node:child_process';

const PNG_MAGIC = Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]);
const REQUIRED_SCREENSHOTS = [
  '01_moderation_workspace.png',
  '02_observable_signals.png',
  '03_signal_guardrails.png',
  '04_manual_measure_applied.png',
  '05_combined_measures.png',
  '06_cause_isolation_lift.png',
  '07_post_restart_effective.png',
  '08_mobile_320px.png',
  '09_desktop_moderation.png',
  '10_english_moderation.png',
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

  async waitModerationSettled() {
    await this.waitForCondition(
      `!document.querySelector('[data-testid="moderation-loading-state"]') && Boolean(document.querySelector('[data-testid="moderation-view"]')) && Boolean(document.querySelector('[data-testid="moderation-signals-panel"]'))`,
      'moderation view settled',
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
    console.log(`DEV33_SCREENSHOT ${filename} bytes=${buf.length} dims=${width}x${height} sha256=${sha256}`);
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
  console.log(`DEV33_BROWSER_VERSIONS node=${process.version} chrome=${browser.browserVersion}`);
  const alphaScope = { kind: 'TENANT', tenant_id: 'proj-alpha' };
  const alphaPrimaryScope = { kind: 'TENANT', tenant_id: 'proj-alpha', resource_id: 'res-alpha-1' };
  const alphaBasicScope = { kind: 'TENANT', tenant_id: 'proj-alpha', resource_id: 'res-alpha-basic' };
  const capturedHashes = {};
  const nowIso = new Date().toISOString().replace(/\.\d{3}Z$/, 'Z');
  const futureUntil = '2027-01-15T12:00:00Z';

  let manualRestrictionId = '';
  let onboardingRestrictionId = '';
  let spamRestrictionId = '';
  let suspSignalId = '';

  // C01: Launch/CSP + Moderation Workspace + RBAC (member/applicant -> 403, foreign -> 404)
  setStep('C01_MODERATION_WORKSPACE');
  const htmlRes = await httpJson(`${opts.baseUrl}/app/`, { method: 'GET' });
  assert(htmlRes.status === 200, `C01_HTML expected 200, got ${htmlRes.status}`);
  const csp = htmlRes.headers.get('content-security-policy') || '';
  assert(csp.includes("default-src 'self'") && !csp.includes('unsafe-eval'), 'C01_CSP invalid');
  const spaRes = await httpJson(`${opts.baseUrl}/app/moderation`, { method: 'GET' });
  assert(spaRes.status === 200 && (spaRes.headers.get('content-type') || '').includes('text/html'), 'C01_SPA /app/moderation');
  const vendorRes = await httpJson(`${opts.baseUrl}/app/vendor/telegram-web-app.js`, { method: 'GET' });
  assert(vendorRes.status === 200 && (vendorRes.headers.get('cache-control') || '').includes('immutable'), 'C01_VENDOR');

  const memberDenyPage = await browser.newIsolatedPage(opts.baseUrl, opts.screenshotDir, { width: 390, height: 844 }, capturedHashes);
  try {
    await memberDenyPage.loginSyntheticApi('member');
    const mr = await memberDenyPage.browserContractCall(
      'CR-08.moderation.projection.v1',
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
      'CR-08.moderation.projection.v1',
      { request_id: randId('req'), scope: alphaScope, input: { resource_id: 'res-alpha-1' } },
      { includeCsrf: false, expectError: true },
    );
    assert(
      ar.status === 404 || ar.status === 403,
      `C01_APPLICANT_DENY expected 404 or 403 (fail-closed TENANT_NOT_VISIBLE/FORBIDDEN), got ${ar.status}`,
    );
  } finally {
    await applicantDenyPage.close();
  }

  const foreignPage = await browser.newIsolatedPage(opts.baseUrl, opts.screenshotDir, { width: 390, height: 844 }, capturedHashes);
  try {
    await foreignPage.loginSyntheticApi('foreign_owner');
    const fr = await foreignPage.browserContractCall(
      'CR-08.moderation.projection.v1',
      { request_id: randId('req'), scope: alphaScope, input: { resource_id: 'res-alpha-1' } },
      { includeCsrf: false, expectError: true },
    );
    assert(fr.status === 404, `C01_FOREIGN_DENY expected 404, got ${fr.status}`);
  } finally {
    await foreignPage.close();
  }

  const ownerPage = await browser.newIsolatedPage(opts.baseUrl, opts.screenshotDir, { width: 390, height: 844 }, capturedHashes);
  try {
    await ownerPage.loginPersona('owner', 'home-owner');
    await ownerPage.clickWhenEnabled('[data-testid="nav-moderation"]');
    await ownerPage.waitModerationSettled();
    await ownerPage.scrollBelowHeader('[data-testid="moderation-view"]', { extraGap: 8 });
    await ownerPage.captureScreenshot('01_moderation_workspace.png', 320, 320);
    console.log('DEV33_CRITERION_01=PASS');

    // C02: Observable Signals (4 seeded signals separated by kind/provenance/telegram_is_bot/violation_proved)
    setStep('C02_OBSERVABLE_SIGNALS');
    for (const sid of ['sig-dev33-bot-1', 'sig-dev33-viol-1', 'sig-dev33-susp-1', 'sig-dev33-unk-1']) {
      await ownerPage.waitForSelector(`[data-testid="signal-card-${sid}"]`);
    }
    const sigAll = await ownerPage.browserContractCall(
      'CR-08.moderation.signals.read.v1',
      { request_id: randId('req'), scope: alphaScope, input: { resource_id: 'res-alpha-1' } },
      { includeCsrf: false },
    );
    assert(sigAll.status === 200 && Array.isArray(sigAll.json?.result?.signals), `C02_SIG_READ failed: ${sigAll.status}`);
    const sigs = sigAll.json.result.signals;
    const botSig = sigs.find((s) => s.signal_id === 'sig-dev33-bot-1');
    const violSig = sigs.find((s) => s.signal_id === 'sig-dev33-viol-1');
    const suspSig = sigs.find((s) => s.signal_id === 'sig-dev33-susp-1');
    const unkSig = sigs.find((s) => s.signal_id === 'sig-dev33-unk-1');
    assert(
      Boolean(botSig && botSig.telegram_is_bot === true && botSig.bot_proved === true && botSig.violation_proved === false),
      `C02_BOT_SIG invalid: ${JSON.stringify(botSig)}`,
    );
    assert(
      Boolean(violSig && violSig.telegram_is_bot === false && violSig.violation_proved === true && violSig.bot_proved === false),
      `C02_VIOL_SIG invalid: ${JSON.stringify(violSig)}`,
    );
    assert(
      Boolean(suspSig && suspSig.telegram_is_bot === false && suspSig.violation_proved === false && suspSig.bot_proved === false),
      `C02_SUSP_SIG invalid: ${JSON.stringify(suspSig)}`,
    );
    assert(
      Boolean(unkSig && unkSig.telegram_is_bot === false && unkSig.violation_proved === false && unkSig.bot_proved === false),
      `C02_UNK_SIG invalid: ${JSON.stringify(unkSig)}`,
    );
    assert(new Set([botSig.provenance, violSig.provenance, suspSig.provenance, unkSig.provenance]).size === 4, 'C02_PROVENANCE not separated');

    // Toggle filter to TELEGRAM_BOT_FLAG then back to ALL
    await ownerPage.selectOptionWhenPresent('[data-testid="signals-filter-select"]', 'TELEGRAM_BOT_FLAG');
    await ownerPage.waitForCondition(
      `Boolean(document.querySelector('[data-testid="signal-card-sig-dev33-bot-1"]')) && !document.querySelector('[data-testid="signal-card-sig-dev33-viol-1"]')`,
      'signals filtered to TELEGRAM_BOT_FLAG',
      10_000,
    );
    await ownerPage.selectOptionWhenPresent('[data-testid="signals-filter-select"]', 'ALL');
    await ownerPage.waitForSelector('[data-testid="signal-card-sig-dev33-unk-1"]');
    await ownerPage.scrollBelowHeader('[data-testid="moderation-signals-panel"]', { extraGap: 10 });
    await ownerPage.captureScreenshot('02_observable_signals.png', 320, 320);
    console.log('DEV33_CRITERION_02=PASS');

    // C03: Signal Guardrails (prohibited evidence bases -> 400; valid SUSPICION via UI form -> violation_proved=false, bot_proved=false)
    setStep('C03_SIGNAL_GUARDRAILS');
    const projC03 = await ownerPage.browserContractCall(
      'CR-08.moderation.projection.v1',
      { request_id: randId('req'), scope: alphaScope, input: { resource_id: 'res-alpha-1' } },
      { includeCsrf: false },
    );
    const modVer0 = Math.max(1, Number(projC03.json?.result?.moderation_version || 1));

    for (const [kind, basis, isBot] of [
      ['CONFIRMED_VIOLATION', 'NAME_SCRIPT_ONLY', false],
      ['CONFIRMED_VIOLATION', 'LANGUAGE_ONLY', false],
      ['CONFIRMED_VIOLATION', 'SILENCE_ONLY', false],
      ['CONFIRMED_VIOLATION', 'MISSING_MEMBERSHIP_ROW', false],
      ['TELEGRAM_BOT_FLAG', 'SILENCE_ONLY', true],
    ]) {
      const bad = await ownerPage.browserContractCall(
        'CR-08.moderation.signal.record.v1',
        {
          request_id: randId('req'),
          scope: alphaScope,
          input: {
            resource_id: 'res-alpha-1',
            subject_id: 'subj-dev33-guard-reject',
            kind,
            provenance: 'test.guardrail',
            evidence_basis: basis,
            source_event_id: randId('ev'),
            observed_at: nowIso,
            watermark_at: nowIso,
            telegram_is_bot: isBot,
            summary: 'Prohibited evidence basis must be rejected',
          },
          idempotency_key: randId('idem'),
          expected_version: modVer0,
        },
        { expectError: true },
      );
      assert(bad.status === 400, `C03_GUARDRAIL_${kind}_${basis} expected 400, got ${bad.status}`);
    }

    // Record valid SUSPICION with SILENCE_ONLY via UI form
    await ownerPage.fillTextField('[data-testid="signal-subject-input"]', 'subj-dev33-susp-check');
    await ownerPage.selectOptionWhenPresent('[data-testid="signal-kind-select"]', 'SUSPICION');
    await ownerPage.selectOptionWhenPresent('[data-testid="signal-basis-select"]', 'SILENCE_ONLY');
    await ownerPage.fillTextField('[data-testid="signal-summary-input"]', 'Silence pattern logged for review (not proved)');
    await ownerPage.clickWhenEnabled('[data-testid="signal-record-submit"]');
    await ownerPage.waitForSelector('[data-testid="moderation-feedback"]', 15_000);

    const sigCheck = await ownerPage.browserContractCall(
      'CR-08.moderation.signals.read.v1',
      { request_id: randId('req'), scope: alphaScope, input: { resource_id: 'res-alpha-1', subject_id: 'subj-dev33-susp-check' } },
      { includeCsrf: false },
    );
    const recSig = (sigCheck.json?.result?.signals || []).find((s) => s.subject_id === 'subj-dev33-susp-check');
    assert(
      Boolean(recSig && recSig.kind === 'SUSPICION' && recSig.violation_proved === false && recSig.bot_proved === false && recSig.telegram_is_bot === false),
      `C03_SUSP_RECORD invalid: ${JSON.stringify(recSig)}`,
    );
    suspSignalId = recSig.signal_id;
    await ownerPage.waitForSelector(`[data-testid="signal-card-${suspSignalId}"]`);
    await ownerPage.scrollBelowHeader(`[data-testid="signal-card-${suspSignalId}"]`, { extraGap: 12 });
    await ownerPage.captureScreenshot('03_signal_guardrails.png', 320, 320);
    console.log('DEV33_CRITERION_03=PASS');

    // C04: Timed MANUAL Measure via UI + BasicGroup 409 + Member 403
    setStep('C04_MANUAL_MEASURE');
    await ownerPage.fillTextField('[data-testid="measure-subject-input"]', 'subj-dev33-combo');
    await ownerPage.selectOptionWhenPresent('[data-testid="measure-cause-select"]', 'MANUAL');
    await ownerPage.fillTextField('[data-testid="measure-until-input"]', futureUntil);
    await ownerPage.fillTextField('[data-testid="measure-reason-input"]', 'Manual timed measure');
    await ownerPage.clickWhenEnabled('[data-testid="measure-apply-submit"]');

    await ownerPage.waitForCondition(
      `(() => {
        const rows = [...document.querySelectorAll('[data-testid^="restriction-row-"]')];
        return rows.some((el) => (el.textContent || '').includes('subj-dev33-combo'));
      })()`,
      'manual restriction row for subj-dev33-combo rendered',
      15_000,
    );

    const projC04 = await ownerPage.browserContractCall(
      'CR-08.moderation.projection.v1',
      { request_id: randId('req'), scope: alphaScope, input: { resource_id: 'res-alpha-1' } },
      { includeCsrf: false },
    );
    const manualRow = (projC04.json?.result?.restrictions || []).find(
      (r) => r.subject_id === 'subj-dev33-combo' && r.cause === 'MANUAL' && r.state === 'IN_FORCE',
    );
    assert(Boolean(manualRow), `C04_MANUAL_ROW_MISSING: ${JSON.stringify(projC04.json?.result?.restrictions)}`);
    manualRestrictionId = manualRow.id;
    const polVer = Math.max(1, Number(projC04.json?.result?.resource_policy_version || 1));

    // BasicGroup res-alpha-basic -> fail closed 409
    const basicDeny = await ownerPage.browserContractCall(
      'CR-08.restriction.apply.v1',
      {
        request_id: randId('req'),
        scope: alphaBasicScope,
        input: {
          resource_id: 'res-alpha-basic',
          subject_selector: 'subj-dev33-combo',
          cause: 'MANUAL',
          until: futureUntil,
          reason: 'BasicGroup must fail closed',
        },
        idempotency_key: randId('idem'),
        expected_version: 1,
      },
      { expectError: true },
    );
    assert(basicDeny.status === 409, `C04_BASIC_GROUP expected 409, got ${basicDeny.status}`);

    // Member -> fail closed 403 on CR-08.restriction.apply.v1
    const memApplyPage = await browser.newIsolatedPage(opts.baseUrl, opts.screenshotDir, { width: 390, height: 844 }, capturedHashes);
    try {
      await memApplyPage.loginSyntheticApi('member');
      const memDeny = await memApplyPage.browserContractCall(
        'CR-08.restriction.apply.v1',
        {
          request_id: randId('req'),
          scope: alphaPrimaryScope,
          input: {
            resource_id: 'res-alpha-1',
            subject_selector: 'subj-dev33-combo',
            cause: 'MANUAL',
            until: futureUntil,
            reason: 'Unauthorized member restrict',
          },
          idempotency_key: randId('idem'),
          expected_version: polVer,
        },
        { expectError: true },
      );
      assert(memDeny.status === 403, `C04_MEMBER_RESTRICT expected 403, got ${memDeny.status}`);
    } finally {
      await memApplyPage.close();
    }

    await ownerPage.scrollBelowHeader(`[data-testid="restriction-row-${manualRestrictionId}"]`, { extraGap: 12 });
    await ownerPage.captureScreenshot('04_manual_measure_applied.png', 320, 320);
    console.log('DEV33_CRITERION_04=PASS');

    // C05: Combined Independent Causes (ONBOARDING + MANUAL + SPAM -> RESTRICTED)
    setStep('C05_COMBINED_MEASURES');
    const onbRes = await ownerPage.browserContractCall('CR-08.restriction.apply.v1', {
      request_id: randId('req'),
      scope: alphaPrimaryScope,
      input: {
        resource_id: 'res-alpha-1',
        subject_selector: 'subj-dev33-combo',
        cause: 'ONBOARDING',
        until: futureUntil,
        reason: 'Onboarding hold co-existing with manual measure',
      },
      idempotency_key: randId('idem'),
      expected_version: polVer,
    });
    assert(onbRes.status === 200 && onbRes.json?.result?.restriction_id, `C05_ONB_APPLY failed: ${onbRes.status}`);
    onboardingRestrictionId = onbRes.json.result.restriction_id;

    const spamRes = await ownerPage.browserContractCall('CR-08.restriction.apply.v1', {
      request_id: randId('req'),
      scope: alphaPrimaryScope,
      input: {
        resource_id: 'res-alpha-1',
        subject_selector: 'subj-dev33-combo',
        cause: 'SPAM',
        until: futureUntil,
        reason: 'Independent spam sanction',
      },
      idempotency_key: randId('idem'),
      expected_version: polVer,
    });
    assert(spamRes.status === 200 && spamRes.json?.result?.restriction_id, `C05_SPAM_APPLY failed: ${spamRes.status}`);
    spamRestrictionId = spamRes.json.result.restriction_id;

    await ownerPage.clickWhenEnabled('[data-testid="moderation-refresh-btn"]');
    await ownerPage.waitModerationSettled();
    await ownerPage.selectOptionWhenPresent('[data-testid="effective-subject-select"]', 'subj-dev33-combo');
    await ownerPage.clickWhenEnabled('[data-testid="effective-refresh-btn"]');
    await ownerPage.waitForCondition(
      `(() => {
        const badge = document.querySelector('[data-testid="effective-state-badge"]')?.textContent || '';
        const causes = document.querySelector('[data-testid="effective-blocking-causes"]')?.textContent || '';
        return /Ограничен|Restricted/i.test(badge)
          && /Онбординг|Onboarding/i.test(causes)
          && /Ручная|Manual/i.test(causes)
          && /Спам|Spam/i.test(causes);
      })()`,
      'combined ONBOARDING+MANUAL+SPAM effective state rendered',
      15_000,
    );

    const eff5 = await ownerPage.browserContractCall(
      'CR-08.moderation.effective.read.v1',
      { request_id: randId('req'), scope: alphaScope, input: { resource_id: 'res-alpha-1', subject_id: 'subj-dev33-combo' } },
      { includeCsrf: false },
    );
    const bc5 = eff5.json?.result?.blocking_causes || [];
    assert(
      eff5.status === 200
        && eff5.json?.result?.effective_state === 'RESTRICTED'
        && bc5.includes('ONBOARDING')
        && bc5.includes('MANUAL')
        && bc5.includes('SPAM'),
      `C05_EFFECTIVE mismatch: ${JSON.stringify(eff5.json?.result)}`,
    );

    await ownerPage.scrollBelowHeader('[data-testid="moderation-effective-panel"]', { extraGap: 10 });
    await ownerPage.captureScreenshot('05_combined_measures.png', 320, 320);
    console.log('DEV33_CRITERION_05=PASS');

    // C06: Cause Isolation Lift (Lift MANUAL & ONBOARDING -> SPAM stays IN_FORCE & RESTRICTED) + UNKNOWN External Readback
    setStep('C06_CAUSE_ISOLATION_LIFT');
    await ownerPage.clickWhenEnabled(`[data-testid="restriction-lift-btn-${manualRestrictionId}"]`);
    await ownerPage.waitForCondition(
      `!document.querySelector('[data-testid="restriction-lift-btn-${manualRestrictionId}"]')`,
      'MANUAL restriction lifted in UI',
      15_000,
    );
    await ownerPage.clickWhenEnabled(`[data-testid="restriction-lift-btn-${onboardingRestrictionId}"]`);
    await ownerPage.waitForCondition(
      `!document.querySelector('[data-testid="restriction-lift-btn-${onboardingRestrictionId}"]')`,
      'ONBOARDING restriction lifted in UI',
      15_000,
    );
    await ownerPage.selectOptionWhenPresent('[data-testid="effective-subject-select"]', 'subj-dev33-combo');
    await ownerPage.clickWhenEnabled('[data-testid="effective-refresh-btn"]');
    await ownerPage.waitForCondition(
      `(() => {
        const badge = document.querySelector('[data-testid="effective-state-badge"]')?.textContent || '';
        const causes = document.querySelector('[data-testid="effective-blocking-causes"]')?.textContent || '';
        return /Ограничен|Restricted/i.test(badge) && /Спам|Spam/i.test(causes);
      })()`,
      'SPAM still blocking after MANUAL & ONBOARDING lift',
      15_000,
    );

    const eff6 = await ownerPage.browserContractCall(
      'CR-08.moderation.effective.read.v1',
      { request_id: randId('req'), scope: alphaScope, input: { resource_id: 'res-alpha-1', subject_id: 'subj-dev33-combo' } },
      { includeCsrf: false },
    );
    const bc6 = eff6.json?.result?.blocking_causes || [];
    assert(
      eff6.status === 200
        && eff6.json?.result?.effective_state === 'RESTRICTED'
        && bc6.includes('SPAM')
        && !bc6.includes('MANUAL')
        && !bc6.includes('ONBOARDING'),
      `C06_ISOLATION mismatch: ${JSON.stringify(eff6.json?.result)}`,
    );

    // Set external readback UNKNOWN for subj-dev33-extcheck (tested post-restart in C07)
    const projC06 = await ownerPage.browserContractCall(
      'CR-08.moderation.projection.v1',
      { request_id: randId('req'), scope: alphaScope, input: { resource_id: 'res-alpha-1' } },
      { includeCsrf: false },
    );
    const modVerC06 = Math.max(1, Number(projC06.json?.result?.moderation_version || 1));
    const extSet = await ownerPage.browserContractCall('CR-08.moderation.external.set.v1', {
      request_id: randId('req'),
      scope: alphaScope,
      input: {
        resource_id: 'res-alpha-1',
        subject_id: 'subj-dev33-extcheck',
        readback_state: 'UNKNOWN',
        reason: 'External Telegram getChatMember unavailable',
      },
      idempotency_key: randId('idem'),
      expected_version: modVerC06,
    });
    assert(extSet.status === 200 && extSet.json?.result?.fact?.readback_state === 'UNKNOWN', `C06_EXT_SET failed: ${extSet.status}`);

    await ownerPage.scrollBelowHeader('[data-testid="effective-blocking-causes"]', { extraGap: 12 });
    await ownerPage.captureScreenshot('06_cause_isolation_lift.png', 320, 320);
    await ownerPage.assertCleanRuntime('C01_06_OWNER');
    await ownerPage.assertNoSecretLeaks('C01_06_OWNER');
    console.log('DEV33_CRITERION_06=PASS');
  } finally {
    await ownerPage.close();
  }

  fs.mkdirSync(path.dirname(opts.stateFile), { recursive: true });
  fs.writeFileSync(
    opts.stateFile,
    JSON.stringify({ manualRestrictionId, onboardingRestrictionId, spamRestrictionId, suspSignalId, capturedHashes }),
    { mode: 0o600 },
  );
}

// ============================================================================
// Phase 2: Core Instance #2 on Fresh Port After SIGTERM Restart (C07..C10 + PNGs 07..10)
// ============================================================================

async function runPhase2(browser, opts) {
  setStep('C07_POST_RESTART_EFFECTIVE');
  assert(fs.existsSync(opts.stateFile), 'Phase 2 requires state file from Phase 1');
  const persisted = JSON.parse(fs.readFileSync(opts.stateFile, 'utf8'));
  const alphaScope = { kind: 'TENANT', tenant_id: 'proj-alpha' };
  const capturedHashes = { ...(persisted.capturedHashes || {}) };

  const modPage = await browser.newIsolatedPage(opts.baseUrl, opts.screenshotDir, { width: 390, height: 844 }, capturedHashes);
  try {
    await modPage.loginPersona('moderator', 'home-moderator');
    await modPage.clickWhenEnabled('[data-testid="nav-moderation"]');
    await modPage.waitModerationSettled();

    // Verify signals, audit_log, active SPAM on subj-dev33-combo, and UNKNOWN external deferred on subj-dev33-extcheck
    for (const sid of ['sig-dev33-bot-1', 'sig-dev33-viol-1', 'sig-dev33-susp-1', 'sig-dev33-unk-1', persisted.suspSignalId]) {
      await modPage.waitForSelector(`[data-testid="signal-card-${sid}"]`);
    }
    await modPage.waitForSelector('[data-testid="moderation-audit-log"]');

    const comboPost = await modPage.browserContractCall(
      'CR-08.moderation.effective.read.v1',
      { request_id: randId('req'), scope: alphaScope, input: { resource_id: 'res-alpha-1', subject_id: 'subj-dev33-combo' } },
      { includeCsrf: false },
    );
    assert(
      comboPost.status === 200
        && comboPost.json?.result?.effective_state === 'RESTRICTED'
        && (comboPost.json?.result?.blocking_causes || []).includes('SPAM'),
      `C07_COMBO_POST mismatch: ${JSON.stringify(comboPost.json?.result)}`,
    );

    const extPost = await modPage.browserContractCall(
      'CR-08.moderation.effective.read.v1',
      { request_id: randId('req'), scope: alphaScope, input: { resource_id: 'res-alpha-1', subject_id: 'subj-dev33-extcheck' } },
      { includeCsrf: false },
    );
    assert(
      extPost.status === 200
        && extPost.json?.result?.effective_state === 'UNKNOWN_EXTERNAL'
        && extPost.json?.result?.raise_rights_deferred === true,
      `C07_EXT_POST mismatch: ${JSON.stringify(extPost.json?.result)}`,
    );

    await modPage.selectOptionWhenPresent('[data-testid="effective-subject-select"]', 'subj-dev33-extcheck');
    await modPage.clickWhenEnabled('[data-testid="effective-refresh-btn"]');
    await modPage.waitForCondition(
      `(() => {
        const badge = document.querySelector('[data-testid="effective-state-badge"]')?.textContent || '';
        const def = document.querySelector('[data-testid="effective-deferred-flag"]')?.textContent || '';
        return /Неизвестно|Unknown/i.test(badge) && /заблокировано|deferred/i.test(def);
      })()`,
      'UNKNOWN_EXTERNAL & raise_rights_deferred rendered post-restart',
      15_000,
    );
    await modPage.scrollBelowHeader('[data-testid="effective-deferred-flag"]', { extraGap: 12 });
    await modPage.captureScreenshot('07_post_restart_effective.png', 320, 320);
    console.log('DEV33_CRITERION_07=PASS');

    // C08: Exact 320x640 Mobile Layout, Zero Horizontal Overflow & >= 44px Touch Targets
    setStep('C08_MOBILE_320PX');
    await modPage.setViewport(320, 640);
    await sleep(160);
    await modPage.assertNoHorizontalOverflow('C08_320PX', true);
    await modPage.evalJs(`window.scrollTo(0, 0)`);
    await sleep(120);
    await modPage.captureScreenshot('08_mobile_320px.png', 320, 320, 320);
    console.log('DEV33_CRITERION_08=PASS');

    // C09: Desktop 1280x800 Layout + Keyboard Tab Focus + Offline Banner Recovery
    setStep('C09_DESKTOP_TAB_OFFLINE');
    await modPage.setViewport(1280, 800);
    await sleep(160);
    await modPage.assertNoHorizontalOverflow('C09_DESKTOP', false);
    await modPage.evalJs(`document.body.focus()`);
    const focused = [];
    for (let i = 0; i < 6; i += 1) {
      await modPage.send('Input.dispatchKeyEvent', { type: 'keyDown', key: 'Tab', code: 'Tab', windowsVirtualKeyCode: 9 });
      await modPage.send('Input.dispatchKeyEvent', { type: 'keyUp', key: 'Tab', code: 'Tab', windowsVirtualKeyCode: 9 });
      const active = await modPage.evalJs(`document.activeElement?.getAttribute('data-testid') || document.activeElement?.tagName || ''`);
      if (active) focused.push(active);
    }
    assert(new Set(focused).size >= 2, `C09_TAB_FOCUS insufficient: ${JSON.stringify(focused)}`);
    await modPage.evalJs(`window.scrollTo(0, 0)`);
    await sleep(120);
    await modPage.captureScreenshot('09_desktop_moderation.png', 1200, 600);

    modPage.allowExpectedNetworkErrors = true;
    try {
      await modPage.send('Network.emulateNetworkConditions', { offline: true, latency: 0, downloadThroughput: 0, uploadThroughput: 0 });
      await modPage.clickWhenEnabled('[data-testid="moderation-refresh-btn"]');
      await modPage.waitForSelector('[data-testid="moderation-offline-banner"]', 12_000);
    } finally {
      await modPage.send('Network.emulateNetworkConditions', { offline: false, latency: 0, downloadThroughput: -1, uploadThroughput: -1 });
      modPage.allowExpectedNetworkErrors = false;
    }
    await modPage.clickWhenEnabled('[data-testid="moderation-refresh-btn"]');
    await modPage.waitModerationSettled();
    console.log('DEV33_CRITERION_09=PASS');

    // C10: Pure English Locale (0 Cyrillic in moderation-view AND header/nav, 0 raw keys) + Matrix JSON
    setStep('C10_ENGLISH_AND_MATRIX');
    await modPage.setViewport(390, 844);
    await sleep(140);
    await modPage.clickWhenEnabled('[data-testid="lang-quick-toggle"]');
    await modPage.waitForCondition(
      `(() => {
        const b = document.querySelector('[data-testid="lang-quick-toggle"]');
        const viewTxt = document.querySelector('[data-testid="moderation-view"]')?.innerText || '';
        const headerTxt = document.querySelector('header')?.innerText || '';
        return Boolean(b && !b.disabled && viewTxt.length > 40 && !/[А-Яа-яЁё]/.test(viewTxt) && !/[А-Яа-яЁё]/.test(headerTxt));
      })()`,
      'EN moderation view & header settled with 0 Cyrillic',
      15_000,
    );
    const enView = await modPage.evalJs(`document.querySelector('[data-testid="moderation-view"]')?.innerText || ''`);
    const enHeader = await modPage.evalJs(`document.querySelector('header')?.innerText || ''`);
    const enViewNoContracts = enView.replace(/CR-\d+\.[a-z0-9_.-]+\.v\d+/gi, '');
    assert(!/[А-Яа-яЁё]/.test(enView), 'C10_EN_CYRILLIC leaked in moderation-view');
    assert(!/[А-Яа-яЁё]/.test(enHeader), 'C10_EN_CYRILLIC leaked in header/nav');
    assert(!/\b(moderation|i18n)\.[a-z]+\.[a-z]+/i.test(enViewNoContracts), 'C10_EN_RAW_KEY leaked in moderation-view');
    await modPage.evalJs(`window.scrollTo(0, 0)`);
    await sleep(120);
    await modPage.captureScreenshot('10_english_moderation.png', 320, 320);

    await modPage.assertCleanRuntime('C07_10_MOD');
    await modPage.assertNoSecretLeaks('C07_10_MOD');
  } finally {
    await modPage.close();
  }

  for (const name of REQUIRED_SCREENSHOTS) {
    assert(Boolean(capturedHashes[name]), `C10_PNG_MISSING ${name}`);
    assert(fs.existsSync(path.join(opts.screenshotDir, name)), `C10_PNG_DISK ${name}`);
  }
  assert(new Set(Object.values(capturedHashes)).size === 10, 'C10_PNG_DISTINCT expected 10 distinct SHA-256 hashes');

  const matrixPayload = {
    features: {
      'FC-MOD-MANUAL': 'PASS',
      'FC-MOD-EFFECTIVE': 'PASS',
      'FC-MOD-SIGNALS': 'PASS',
    },
    restart_persisted: true,
    cause_isolation_verified: true,
    signal_separation_verified: true,
    scenarios_count: 10,
    matrix: {
      c01_moderation_workspace_rbac_and_foreign_404: 'PASS',
      c02_observable_signals_separation_and_filter: 'PASS',
      c03_signal_guardrails_400_and_suspicion_record: 'PASS',
      c04_manual_measure_applied_basic_409_member_403: 'PASS',
      c05_combined_onboarding_manual_spam_effective: 'PASS',
      c06_cause_isolation_lift_preserves_spam_and_unknown_ext: 'PASS',
      c07_post_restart_pg_durability_and_deferred_raise: 'PASS',
      c08_mobile_320px_zero_overflow_touch_targets: 'PASS',
      c09_desktop_1280px_tab_focus_and_offline_banner: 'PASS',
      c10_english_locale_clean_runtime_and_10_pngs: 'PASS',
    },
  };
  console.log(`DEV33_MODERATION_MATRIX_JSON=${JSON.stringify(matrixPayload)}`);
  console.log('DEV33_CRITERION_10=PASS');
  console.log('TELEGRAM_LIVE_GUI_NOT_RUN=true');
}

async function main() {
  const opts = parseArgs(process.argv);
  const _adapterToken = readAdapterToken(opts.adapterSecretFile);
  const chromePath = findChromeBinary(opts.chromeBin);
  const debugPort = await allocateLoopbackPort();
  const userDataDir = path.join(
    path.dirname(opts.stateFile),
    `chrome-profile-dev33-p${opts.phase}-${crypto.randomBytes(4).toString('hex')}`,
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
  console.error(`DEV33_BROWSER_FAIL: ${currentStepTag}: ${msg}`);
  process.exit(1);
});
