#!/usr/bin/env node
/**
 * DEV-28 Stream 9 Real Headless Chromium CDP End-to-End Harness.
 *
 * Pure Node 22.14.0 ESM (zero npm runtime dependencies) driving real Chromium
 * against a live `--release genezis-core` + signed Mini App bundle + isolated
 * TLS verify-full PostgreSQL (`dev28_core`) across a real `SIGTERM` restart.
 *
 * Covers Criteria C01..C10, Scenarios A..L, 10/7/4 + 1/3 control cohort vector,
 * DEV28_METRICS_VECTOR_JSON, and all 18 distinct validated clean PNG screenshots.
 */
import fs from 'node:fs';
import path from 'node:path';
import crypto from 'node:crypto';
import net from 'node:net';
import { spawn } from 'node:child_process';

const PNG_MAGIC = Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]);
const DISALLOWED_PNG_CHUNKS = new Set(['tEXt', 'zTXt', 'iTXt']);

const REQUIRED_SCREENSHOTS = [
  '01_source_capture_mobile.png',
  '02_observed_campaign_self_report.png',
  '03_first_last_touch.png',
  '04_confirmed_reentry.png',
  '05_source_answer_read.png',
  '06_source_correction_form.png',
  '07_source_correction_saved.png',
  '08_source_delete_confirmation.png',
  '09_source_deleted_status.png',
  '10_analytics_overview.png',
  '11_analytics_source_groups.png',
  '12_analytics_coverage.png',
  '13_analytics_period_filter.png',
  '14_analytics_suppressed.png',
  '15_analytics_empty.png',
  '16_mobile_320px.png',
  '17_desktop_analytics.png',
  '18_analytics_english.png',
];

let currentStepTag = 'INIT';

function setStep(tag) {
  currentStepTag = tag;
}

function assert(cond, message) {
  if (!cond) {
    throw new Error(`${currentStepTag}: ${message}`);
  }
}

function sleep(ms) {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

function randId(prefix) {
  return `${prefix}-${crypto.randomBytes(6).toString('hex')}`;
}

function parseArgs(argv) {
  const out = {};
  for (let i = 2; i < argv.length; i += 1) {
    const key = argv[i];
    if (!key.startsWith('--')) continue;
    const name = key.slice(2);
    const val = argv[i + 1];
    if (val === undefined || val.startsWith('--')) {
      out[name] = 'true';
    } else {
      out[name] = val;
      i += 1;
    }
  }
  const phase = Number(out.phase || '0');
  assert(phase === 1 || phase === 2, `invalid --phase ${out.phase}`);
  assert(out['base-url'], 'missing --base-url');
  assert(out['adapter-secret-file'], 'missing --adapter-secret-file');
  assert(out['screenshot-dir'], 'missing --screenshot-dir');
  assert(out['state-file'], 'missing --state-file');
  return {
    phase,
    baseUrl: out['base-url'].replace(/\/+$/, ''),
    adapterSecretFile: out['adapter-secret-file'],
    screenshotDir: out['screenshot-dir'],
    stateFile: out['state-file'],
    chromeBin: out['chrome-bin'] || process.env.DEV28_CHROME_BIN || '',
  };
}

function readAdapterToken(filePath) {
  const raw = JSON.parse(fs.readFileSync(filePath, 'utf8'));
  const token = raw?.token || raw?.session_token || '';
  assert(typeof token === 'string' && token.length >= 16, 'adapter secret file missing token');
  return token;
}

function findChromeBinary(explicit) {
  const candidates = [
    explicit,
    process.env.DEV28_CHROME_BIN,
    process.env.CHROME_BIN,
    '/usr/bin/google-chrome',
    '/usr/bin/google-chrome-stable',
    '/usr/bin/chromium',
    '/usr/bin/chromium-browser',
  ].filter(Boolean);
  for (const c of candidates) {
    try {
      if (fs.statSync(c).isFile()) return c;
    } catch {
      // keep searching
    }
  }
  throw new Error('unable to locate Chromium/Chrome executable');
}

function allocateLoopbackPort() {
  return new Promise((resolve, reject) => {
    const srv = net.createServer();
    srv.unref();
    srv.on('error', reject);
    srv.listen(0, '127.0.0.1', () => {
      const addr = srv.address();
      const port = typeof addr === 'object' && addr ? addr.port : 0;
      srv.close((err) => (err ? reject(err) : resolve(port)));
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
    // non-json response
  }
  return { status: res.status, headers: res.headers, text, json };
}

async function postAttributionEvent(baseUrl, adapterToken, payload) {
  const res = await httpJson(`${baseUrl}/v2/testing/attribution-event`, {
    method: 'POST',
    headers: {
      'Content-Type': 'application/json',
      'X-Functional-Session-Token': adapterToken,
    },
    body: JSON.stringify(payload),
  });
  return res;
}

function verifyPngBuffer(buf, filename, minW, minH) {
  assert(buf.length > 64, `${filename}: PNG too small (${buf.length}B)`);
  assert(buf.subarray(0, 8).equals(PNG_MAGIC), `${filename}: invalid PNG magic`);
  let offset = 8;
  let width = 0;
  let height = 0;
  let sawIhdr = false;
  let sawIdat = false;
  let sawIend = false;
  while (offset < buf.length) {
    assert(offset + 12 <= buf.length, `${filename}: truncated PNG chunk`);
    const len = buf.readUInt32BE(offset);
    const type = buf.subarray(offset + 4, offset + 8).toString('ascii');
    const dataStart = offset + 8;
    const dataEnd = dataStart + len;
    const crcEnd = dataEnd + 4;
    assert(crcEnd <= buf.length, `${filename}: truncated chunk payload (${type})`);
    assert(!DISALLOWED_PNG_CHUNKS.has(type), `${filename}: disallowed PNG text chunk ${type}`);
    if (type === 'IHDR') {
      assert(!sawIhdr && len === 13, `${filename}: invalid IHDR`);
      width = buf.readUInt32BE(dataStart);
      height = buf.readUInt32BE(dataStart + 4);
      sawIhdr = true;
    } else if (type === 'IDAT') {
      sawIdat = true;
    } else if (type === 'IEND') {
      assert(len === 0 && crcEnd === buf.length, `${filename}: invalid IEND`);
      sawIend = true;
      break;
    }
    offset = crcEnd;
  }
  assert(sawIhdr && sawIdat && sawIend, `${filename}: incomplete PNG structure`);
  assert(
    width >= minW && height >= minH,
    `${filename}: dims ${width}x${height} below minimum ${minW}x${minH}`,
  );
  const sha256 = crypto.createHash('sha256').update(buf).digest('hex');
  return { bytes: buf.length, width, height, sha256 };
}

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
      '--disable-gpu',
      '--disable-dev-shm-usage',
      '--disable-background-networking',
      '--disable-default-apps',
      '--disable-extensions',
      '--disable-sync',
      '--disable-translate',
      '--metrics-recording-only',
      '--mute-audio',
      '--no-first-run',
      '--safebrowsing-disable-auto-update',
      '--disable-features=Translate,BackForwardCache',
      '--window-size=390,844',
      `--remote-debugging-address=127.0.0.1`,
      `--remote-debugging-port=${this.debugPort}`,
      `--user-data-dir=${this.userDataDir}`,
      'about:blank',
    ];
    this.proc = spawn(this.chromePath, args, { stdio: ['ignore', 'ignore', 'pipe'] });
    let chromeStderr = '';
    this.proc.stderr.on('data', (chunk) => {
      if (chromeStderr.length < 4096) chromeStderr += chunk.toString('utf8');
    });

    const deadline = Date.now() + 20_000;
    let versionInfo = null;
    while (Date.now() < deadline) {
      if (this.proc.exitCode !== null) {
        throw new Error(`Chromium exited early (${this.proc.exitCode}): ${chromeStderr.slice(0, 300)}`);
      }
      try {
        const res = await httpJson(`http://127.0.0.1:${this.debugPort}/json/version`);
        if (res.status === 200 && res.json?.webSocketDebuggerUrl) {
          versionInfo = res.json;
          break;
        }
      } catch {
        // retry
      }
      await sleep(100);
    }
    assert(versionInfo, 'timed out waiting for Chromium CDP /json/version');
    this.browserVersion = String(versionInfo.Browser || 'chromium');

    await new Promise((resolve, reject) => {
      const ws = new WebSocket(versionInfo.webSocketDebuggerUrl);
      this.ws = ws;
      ws.addEventListener('open', () => resolve());
      ws.addEventListener('error', (err) => reject(new Error(`CDP websocket error: ${err.message || err}`)));
      ws.addEventListener('message', (ev) => {
        const msg = JSON.parse(String(ev.data));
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
          const key = `${msg.sessionId || ''}:${msg.method}`;
          const set = this.listeners.get(key);
          if (set) {
            for (const fn of set) {
              try {
                fn(msg.params || {});
              } catch {
                // listener errors surfaced via assertions
              }
            }
          }
        }
      });
    });
  }

  send(method, params = {}, sessionId = undefined) {
    return new Promise((resolve, reject) => {
      const id = this.nextId++;
      this.pending.set(id, { resolve, reject, method });
      const payload = { id, method, params };
      if (sessionId) payload.sessionId = sessionId;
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

  async newIsolatedPage(baseUrl, screenshotDir, viewport = { width: 390, height: 844 }, hashRegistry = null) {
    const { browserContextId } = await this.send('Target.createBrowserContext', {
      disposeOnDetach: true,
    });
    const { targetId } = await this.send('Target.createTarget', {
      url: 'about:blank',
      browserContextId,
      width: viewport.width,
      height: viewport.height,
    });
    const { sessionId } = await this.send('Target.attachToTarget', {
      targetId,
      flatten: true,
    });
    const page = new IsolatedPage(
      this,
      browserContextId,
      targetId,
      sessionId,
      baseUrl,
      screenshotDir,
      hashRegistry,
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
      this.proc.kill('SIGKILL');
    }
    try {
      fs.rmSync(this.userDataDir, { recursive: true, force: true });
    } catch {
      // ignore
    }
  }
}

class IsolatedPage {
  constructor(browser, browserContextId, targetId, sessionId, baseUrl, screenshotDir, hashRegistry) {
    this.browser = browser;
    this.browserContextId = browserContextId;
    this.targetId = targetId;
    this.sessionId = sessionId;
    this.baseUrl = baseUrl;
    this.baseOrigin = new URL(baseUrl).origin;
    this.screenshotDir = screenshotDir;
    this.hashRegistry = hashRegistry;
    this.consoleErrors = [];
    this.pageExceptions = [];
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
          const text = (params.args || [])
            .map((a) => a.value ?? a.description ?? '')
            .join(' ')
            .slice(0, 240);
          this.consoleErrors.push(text);
        }
      }),
      this.browser.on(this.sessionId, 'Network.requestWillBeSent', (params) => {
        const url = params?.request?.url || '';
        if (url.startsWith('http://') || url.startsWith('https://')) {
          try {
            const orig = new URL(url).origin;
            if (orig !== this.baseOrigin) {
              this.externalOrigins.push(orig);
            }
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
    const res = await this.send('Runtime.evaluate', {
      expression,
      awaitPromise: true,
      returnByValue: true,
    });
    if (res.exceptionDetails) {
      const msg = res.exceptionDetails.exception?.description
        || res.exceptionDetails.text
        || 'Runtime.evaluate exception';
      throw new Error(`${currentStepTag}: JS eval error: ${msg}`);
    }
    return res.result ? res.result.value : undefined;
  }

  async waitForCondition(jsExpr, label, timeoutMs = 15_000) {
    const deadline = Date.now() + timeoutMs;
    while (Date.now() < deadline) {
      const ok = await this.evalJs(`Boolean(${jsExpr})`);
      if (ok) return;
      await sleep(80);
    }
    const diag = await this.evalJs(`({
      path: location.pathname,
      testids: [...document.querySelectorAll('[data-testid]')].slice(0, 45).map((e) => e.getAttribute('data-testid')),
      textSample: (document.body.innerText || '').slice(0, 320),
    })`).catch(() => ({}));
    throw new Error(`${currentStepTag} timeout waiting for ${label}; dom=${JSON.stringify(diag)}`);
  }

  async waitForSelector(selector, timeoutMs = 15_000) {
    const selJson = JSON.stringify(selector);
    await this.waitForCondition(`document.querySelector(${selJson}) !== null`, selector, timeoutMs);
  }

  async waitForGone(selector, timeoutMs = 15_000) {
    const selJson = JSON.stringify(selector);
    await this.waitForCondition(`document.querySelector(${selJson}) === null`, `gone:${selector}`, timeoutMs);
  }

  async exists(selector) {
    return this.evalJs(`document.querySelector(${JSON.stringify(selector)}) !== null`);
  }

  async textOf(selector) {
    return this.evalJs(
      `(() => { const el = document.querySelector(${JSON.stringify(selector)}); return el ? (el.textContent || '').trim() : null; })()`,
    );
  }

  async click(selector) {
    await this.waitForSelector(selector);
    const clicked = await this.evalJs(`(() => {
      const el = document.querySelector(${JSON.stringify(selector)});
      if (!el) return 'MISSING';
      if (el.disabled) return 'DISABLED';
      el.scrollIntoView({ block: 'center', inline: 'nearest' });
      el.click();
      return 'OK';
    })()`);
    assert(clicked === 'OK', `click(${selector}) failed: ${clicked}`);
  }

  async clickWhenEnabled(selector, timeoutMs = 15_000) {
    const selJson = JSON.stringify(selector);
    await this.waitForCondition(
      `(() => { const el = document.querySelector(${selJson}); return Boolean(el && !el.disabled); })()`,
      `enabled:${selector}`,
      timeoutMs,
    );
    await this.click(selector);
  }

  async fillInput(selector, value) {
    await this.waitForSelector(selector);
    const res = await this.evalJs(`(() => {
      const el = document.querySelector(${JSON.stringify(selector)});
      if (!el) return 'MISSING';
      const proto = el.tagName === 'TEXTAREA' ? window.HTMLTextAreaElement.prototype : window.HTMLInputElement.prototype;
      const setter = Object.getOwnPropertyDescriptor(proto, 'value').set;
      setter.call(el, ${JSON.stringify(value)});
      el.dispatchEvent(new Event('input', { bubbles: true }));
      el.dispatchEvent(new Event('change', { bubbles: true }));
      return 'OK';
    })()`);
    assert(res === 'OK', `fillInput(${selector}) failed: ${res}`);
  }

  async selectOption(selector, value) {
    await this.waitForSelector(selector);
    const res = await this.evalJs(`(() => {
      const el = document.querySelector(${JSON.stringify(selector)});
      if (!el) return 'MISSING';
      const setter = Object.getOwnPropertyDescriptor(window.HTMLSelectElement.prototype, 'value').set;
      setter.call(el, ${JSON.stringify(value)});
      el.dispatchEvent(new Event('input', { bubbles: true }));
      el.dispatchEvent(new Event('change', { bubbles: true }));
      return el.value;
    })()`);
    assert(res === value, `selectOption(${selector}, ${value}) got ${res}`);
  }

  async selectOptionWhenPresent(selector, value, timeoutMs = 15_000) {
    const selJson = JSON.stringify(selector);
    const valJson = JSON.stringify(value);
    await this.waitForCondition(
      `(() => { const el = document.querySelector(${selJson}); return Boolean(el && !el.disabled && [...el.options].some((o) => o.value === ${valJson} && !o.disabled)); })()`,
      `option(${selector}=${value})`,
      timeoutMs,
    );
    await this.selectOption(selector, value);
  }

  async scrollBelowHeader(selector, { extraGap = 14, minDeltaFromY = null } = {}) {
    await this.waitForSelector(selector);
    const metrics = await this.evalJs(`(() => {
      const header = document.querySelector('[data-testid="app-header"]');
      const headerBottom = header ? Math.ceil(header.getBoundingClientRect().bottom) : 56;
      const el = document.querySelector(${JSON.stringify(selector)});
      if (!el) return { ok: false };
      let rect = el.getBoundingClientRect();
      const avail = Math.max(80, window.innerHeight - headerBottom - 16);
      const desiredTop = Math.min(
        headerBottom + ${Number(extraGap)},
        Math.max(headerBottom + 8, window.innerHeight - Math.min(Math.ceil(rect.height), Math.floor(avail * 0.7)) - 16),
      );
      let targetY = Math.max(0, Math.round(window.scrollY + rect.top - desiredTop));
      window.scrollTo(0, targetY);
      let afterY = Math.round(window.scrollY);
      const refY = ${minDeltaFromY === null ? 'null' : Number(minDeltaFromY)};
      if (refY !== null && Math.abs(afterY - refY) < 24) {
        const candidates = [
          afterY - 120,
          afterY + 120,
          afterY - 48,
          afterY + 48,
          afterY - 28,
          afterY + 28,
        ].map((y) => Math.max(0, y));
        let picked = false;
        for (const candY of candidates) {
          window.scrollTo(0, candY);
          const curY = Math.round(window.scrollY);
          const candRect = el.getBoundingClientRect();
          if (
            Math.abs(curY - refY) >= 24
            && candRect.bottom > headerBottom
            && candRect.top < window.innerHeight
          ) {
            afterY = curY;
            picked = true;
            break;
          }
        }
        if (!picked) {
          window.scrollTo(0, targetY);
          afterY = Math.round(window.scrollY);
        }
      }
      rect = el.getBoundingClientRect();
      return {
        ok: true,
        headerBottom,
        afterY,
        top: Math.round(rect.top),
        bottom: Math.round(rect.bottom),
        visible: rect.bottom > headerBottom && rect.top < window.innerHeight,
      };
    })()`);
    assert(
      metrics.ok && metrics.visible,
      `scrollBelowHeader(${selector}) target not visible below header: ${JSON.stringify(metrics)}`,
    );
    await sleep(120);
    return metrics;
  }

  async loginPersona(persona, expectedHomeTestId) {
    await this.navigate('/app/entry');
    await this.waitForSelector('[data-testid="entry-card"]');
    await this.waitForSelector('[data-testid="persona-select"]');
    await this.selectOption('[data-testid="persona-select"]', persona);
    await this.clickWhenEnabled('[data-testid="entry-submit-btn"]');
    await this.waitForSelector(`[data-testid="${expectedHomeTestId}"]`, 18_000);
    await this.waitForGone('[data-testid="state-loading"]', 18_000);
    await sleep(120);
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
      entryRes.status === 200 && typeof entryRes.json?.launch_context === 'string' && entryRes.json.launch_context.length > 0,
      `loginSyntheticApi(${persona}) synthetic-entry failed: status=${entryRes.status} code=${entryRes.json?.code || 'NONE'}`,
    );
    const entry = entryRes.json;
    const estRes = await this.browserContractCall(
      'CR-02.session.establish.v1',
      {
        request_id: randId('sess-est'),
        scope: { kind: 'TENANT', tenant_id: entry.default_tenant_id || 'proj-alpha' },
        input: {
          launch_context: entry.launch_context,
          bot_id: entry.bot_id,
          resource_id: entry.resource_id,
        },
        idempotency_key: randId('idem-est'),
        expected_version: 1,
      },
      { includeCsrf: false },
    );
    assert(
      estRes.status === 200 && Boolean(estRes.json?.result?.session_id),
      `loginSyntheticApi(${persona}) session.establish failed: status=${estRes.status} code=${estRes.json?.code || 'NONE'}`,
    );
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

  async assertCleanRuntime(label) {
    assert(this.pageExceptions.length === 0, `${label}: page exceptions: ${this.pageExceptions.join('; ')}`);
    assert(this.consoleErrors.length === 0, `${label}: console errors: ${this.consoleErrors.join('; ')}`);
    assert(this.failedAssets.length === 0, `${label}: failed assets: ${this.failedAssets.join('; ')}`);
    assert(this.externalOrigins.length === 0, `${label}: external origins: ${this.externalOrigins.join('; ')}`);
  }

  async assertNoSecretOrAnswerLeaks(label) {
    const leaks = await this.evalJs(`(() => {
      const bad = [];
      const tokPat = new RegExp(
        ['DEV14', 'TEST:'].join('_') + '|' +
        ['DEV26', 'TEST:'].join('_') + '|' +
        ['DEV27', 'TEST:'].join('_') + '|' +
        ['DEV28', 'TEST:'].join('_') + '|' +
        '\\\\b\\\\d{6,}:[A-Za-z0-9_-]{20,}\\\\b',
        'i',
      );
      const secPats = [tokPat, /genezis_session/i, /genezis_csrf/i, /postgres(ql)?:\\/\\//i, /-----BEGIN/i];
      const answerPats = [/ch-telegram-channel/i, /ch-friend-referral/i, /ch-other/i, /accepted_rules/i, /other_text/i];
      for (const [name, store] of [['localStorage', window.localStorage], ['sessionStorage', window.sessionStorage]]) {
        for (let i = 0; i < store.length; i += 1) {
          const k = store.key(i) || '';
          const v = store.getItem(k) || '';
          if (secPats.some((p) => p.test(k) || p.test(v))) {
            bad.push(name + ':SECRET:' + k);
          }
          if (answerPats.some((p) => p.test(k) || p.test(v))) {
            bad.push(name + ':ANSWER:' + k);
          }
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
    const metrics = await this.evalJs(`({ scrollW: document.documentElement.scrollWidth, innerW: window.innerWidth })`);
    assert(
      metrics.scrollW <= metrics.innerW + 1,
      `${label}: horizontal overflow scrollW=${metrics.scrollW} > innerW=${metrics.innerW}`,
    );
  }

  async assertTouchTargets(label) {
    const violations = await this.evalJs(`(() => {
      const bad = [];
      const els = document.querySelectorAll('button, a[href], select, [role="button"], [role="switch"]');
      for (const el of els) {
        const style = window.getComputedStyle(el);
        if (style.display === 'none' || style.visibility === 'hidden') continue;
        if (el.classList.contains('skip-link')) continue;
        const rect = el.getBoundingClientRect();
        if (rect.width === 0 || rect.height === 0) continue;
        let hitH = rect.height;
        const lbl = el.closest('label');
        if (lbl) hitH = Math.max(hitH, lbl.getBoundingClientRect().height);
        if (hitH < 43.5) {
          bad.push((el.getAttribute('data-testid') || el.tagName) + ':' + Math.round(hitH) + 'px');
        }
      }
      return bad;
    })()`);
    assert(Array.isArray(violations) && violations.length === 0, `${label}: touch targets < 44px: ${JSON.stringify(violations)}`);
  }

  async assertNoRawI18nKeys(label) {
    const rawKeys = await this.evalJs(`(() => {
      const txt = document.body.innerText || '';
      const cleaned = txt.replace(/\\bCR-\\d{2}\\.[a-zA-Z0-9_.]+\\.v\\d+\\b/g, ' ');
      return (cleaned.match(/\\b(?:app|entry|home|settings|reentry|states|roles|unavailable|dialog|analytics)\\.[a-zA-Z0-9_.]+\\b/g) || []).slice(0, 10);
    })()`);
    assert(Array.isArray(rawKeys) && rawKeys.length === 0, `${label}: raw i18n keys: ${JSON.stringify(rawKeys)}`);
  }

  async captureScreenshot(filename, minW = 320, minH = 320) {
    await this.evalJs(`new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(() => setTimeout(r, 120))))`);
    const { data } = await this.send('Page.captureScreenshot', { format: 'png', fromSurface: true });
    const buf = Buffer.from(data, 'base64');
    const info = verifyPngBuffer(buf, filename, minW, minH);
    if (this.hashRegistry) {
      for (const [existingName, existingSha] of Object.entries(this.hashRegistry)) {
        assert(
          existingSha !== info.sha256,
          `duplicate screenshot sha256 between ${existingName} and ${filename} (${info.sha256})`,
        );
      }
      this.hashRegistry[filename] = info.sha256;
    }
    fs.mkdirSync(this.screenshotDir, { recursive: true });
    fs.writeFileSync(path.join(this.screenshotDir, filename), buf);
    console.log(`DEV28_SCREENSHOT ${filename} bytes=${info.bytes} dims=${info.width}x${info.height} sha256=${info.sha256}`);
    return info;
  }

  async close() {
    for (const off of this.unsubs) off();
    this.unsubs = [];
    await this.browser.send('Target.closeTarget', { targetId: this.targetId }).catch(() => {});
    await this.browser.send('Target.disposeBrowserContext', { browserContextId: this.browserContextId }).catch(() => {});
  }
}

async function runPhase1(browser, opts, adapterToken) {
  console.log(`DEV28_BROWSER_VERSIONS node=${process.version} chrome=${browser.browserVersion}`);
  const alphaScope = { kind: 'TENANT', tenant_id: 'proj-alpha' };
  const capturedHashes = {};

  // =========================================================================
  // CRITERION 01: /app/entry, /app/analytics, CSP, Vendored TG Bridge, Clean Runtime
  // =========================================================================
  {
    setStep('C01_ROUTES');
    const htmlRes = await httpJson(`${opts.baseUrl}/app/`, { method: 'GET' });
    assert(htmlRes.status === 200, `C01_HTML expected 200, got ${htmlRes.status}`);
    assert((htmlRes.headers.get('content-type') || '').toLowerCase().includes('text/html'), 'C01_HTML content-type');
    assert((htmlRes.headers.get('cache-control') || '').toLowerCase().includes('no-store'), 'C01_CACHE no-store');
    assert((htmlRes.headers.get('x-content-type-options') || '').toLowerCase() === 'nosniff', 'C01_NOSNIFF');
    const csp = htmlRes.headers.get('content-security-policy') || '';
    for (const d of [
      "default-src 'self'",
      "script-src 'self'",
      "object-src 'none'",
      "base-uri 'none'",
      "frame-ancestors 'self' https://web.telegram.org",
    ]) {
      assert(csp.includes(d), `C01_CSP missing ${d}`);
    }
    assert(!csp.includes('unsafe-eval'), 'C01_CSP unsafe-eval forbidden');

    for (const route of ['/app/entry', '/app/owner', '/app/community', '/app/onboarding', '/app/analytics']) {
      const r = await httpJson(`${opts.baseUrl}${route}`, { method: 'GET' });
      assert(r.status === 200 && (r.headers.get('content-type') || '').includes('text/html'), `C01_SPA ${route}`);
    }
    const vendorRes = await httpJson(`${opts.baseUrl}/app/vendor/telegram-web-app.js`, { method: 'GET' });
    assert(vendorRes.status === 200 && (vendorRes.headers.get('cache-control') || '').includes('immutable'), 'C01_VENDOR');

    const smokePage = await browser.newIsolatedPage(opts.baseUrl, opts.screenshotDir, { width: 390, height: 844 }, capturedHashes);
    try {
      await smokePage.loginPersona('owner', 'home-owner');
      const hasTg = await smokePage.evalJs(`Boolean(window.Telegram && window.Telegram.WebApp)`);
      assert(hasTg, 'C01_BRIDGE vendored Telegram.WebApp missing');
      await smokePage.waitForSelector('[data-testid="nav-analytics"]');
      await smokePage.clickWhenEnabled('[data-testid="nav-analytics"]');
      await smokePage.waitForSelector('[data-testid="analytics-view"]');
      await smokePage.assertCleanRuntime('C01_SMOKE');
      await smokePage.assertNoSecretOrAnswerLeaks('C01_SMOKE');
    } finally {
      await smokePage.close();
    }
    console.log('DEV28_CRITERION_01=PASS');
  }

  // =========================================================================
  // CRITERION 02: Source Capture, Active Campaign Mapping v1 & 5x Dedup
  // PNGs: 01_source_capture_mobile.png, 02_observed_campaign_self_report.png
  // =========================================================================
  let applicantSubId = '';
  let applicantDeleteCorrId = '';
  let firstEvidenceId = '';

  const applicantPage = await browser.newIsolatedPage(opts.baseUrl, opts.screenshotDir, { width: 390, height: 844 }, capturedHashes);
  try {
    setStep('C02_CAPTURE_DEDUP');
    // Publish active CampaignMappingRevision v1 on comm-alpha
    const mapV1 = await postAttributionEvent(opts.baseUrl, adapterToken, {
      kind: 'CAMPAIGN_MAPPING_PUBLISH',
      tenant_id: 'proj-alpha',
      community_id: 'comm-alpha',
      mapping_id: 'map-alpha',
      activate: true,
      routes: [
        {
          route_fingerprint: 'fp-invite-alpha-tg-01',
          observed_invite: 'invite-alpha-tg-01',
          campaign_id: 'camp-alpha-tg-v1',
          category_tag: 'telegram_channel',
        },
      ],
    });
    assert(
      mapV1.status === 200 && mapV1.json?.result?.revision === 1 && mapV1.json?.result?.active === true,
      `C02_MAP_V1 failed: status=${mapV1.status} body=${JSON.stringify(mapV1.json)}`,
    );

    // Record INITIAL_PRESENT for applicant on comm-alpha
    const initObs = await postAttributionEvent(opts.baseUrl, adapterToken, {
      kind: 'REENTRY_OBSERVATION',
      tenant_id: 'proj-alpha',
      community_id: 'comm-alpha',
      subject_id: 'subj-dev25-applicant',
      event_kind: 'INITIAL_PRESENT',
      dedup_key: 'gen-init-applicant-alpha-1',
    });
    assert(
      initObs.status === 200 && initObs.json?.result?.entry_generation === 1,
      `C02_INIT_PRESENT failed: status=${initObs.status} body=${JSON.stringify(initObs.json)}`,
    );

    // 5x replay of identical (provider, binding_id, update_key) OBSERVED_ROUTE -> strictly 1 insert + 4 dedups
    let firstAcceptedAt = '';
    for (let attempt = 1; attempt <= 5; attempt += 1) {
      const obs = await postAttributionEvent(opts.baseUrl, adapterToken, {
        kind: 'OBSERVED_ROUTE',
        tenant_id: 'proj-alpha',
        community_id: 'comm-alpha',
        subject_id: 'subj-dev25-applicant',
        provider: 'telegram_synthetic',
        binding_id: 'bind-alpha-01',
        update_key: 'upd-dev28-dedup-01',
        observed_invite: 'invite-alpha-tg-01',
        observed_synthetic: true,
        entry_generation: 1,
      });
      assert(obs.status === 200 && obs.json?.result, `C02_OBS attempt=${attempt} failed: ${obs.status}`);
      const r = obs.json.result;
      if (attempt === 1) {
        assert(r.inserted === true && r.deduplicated === false, `C02_DEDUP attempt 1 expected inserted=true, got ${JSON.stringify(r)}`);
        assert(r.campaign_id === 'camp-alpha-tg-v1' && r.campaign_revision === 1, `C02_DEDUP campaign mismatch: ${JSON.stringify(r)}`);
        firstEvidenceId = String(r.evidence_id || '');
        firstAcceptedAt = String(r.accepted_at || '');
        assert(firstEvidenceId.length > 0 && firstAcceptedAt.length > 0, 'C02_DEDUP missing evidence_id/accepted_at');
      } else {
        assert(
          r.inserted === false && r.deduplicated === true && r.evidence_id === firstEvidenceId && r.accepted_at === firstAcceptedAt,
          `C02_DEDUP attempt ${attempt} expected idempotent dedup, got ${JSON.stringify(r)}`,
        );
      }
    }

    // Applicant opens Onboarding Form on comm-alpha, selects source, captures 01, submits, captures 02
    await applicantPage.loginPersona('applicant', 'home-applicant');
    await applicantPage.clickWhenEnabled('[data-testid="nav-onboarding"]');
    await applicantPage.waitForSelector('[data-testid="onb-landing-view"]');
    await applicantPage.selectOptionWhenPresent('[data-testid="onb-ws-community-select"]', 'comm-alpha');
    await applicantPage.clickWhenEnabled('[data-testid="onb-landing-start-btn"]');
    await applicantPage.waitForSelector('[data-testid="onb-form-view"]');
    await applicantPage.clickWhenEnabled('[data-testid="onb-form-choice-ch-telegram-channel"]');
    await applicantPage.scrollBelowHeader('[data-testid="onb-form-view"]', { extraGap: 12 });
    await applicantPage.captureScreenshot('01_source_capture_mobile.png', 320, 320);

    await applicantPage.clickWhenEnabled('[data-testid="onb-form-rules-checkbox"]');
    await applicantPage.clickWhenEnabled('[data-testid="onb-form-submit-btn"]');
    await applicantPage.waitForSelector('[data-testid="onb-status-view"]');
    await applicantPage.waitForSelector('[data-testid="attr-capture-summary"]');
    await applicantPage.waitForSelector('[data-testid="source-read-panel"]');
    await applicantPage.scrollBelowHeader('[data-testid="attr-capture-summary"]', { extraGap: 12 });
    await applicantPage.captureScreenshot('02_observed_campaign_self_report.png', 320, 320);

    const selfProj = await applicantPage.browserContractCall(
      'CR-04.onboarding.projection.v1',
      { request_id: randId('req'), scope: alphaScope, input: { community_id: 'comm-alpha', view: 'SELF' } },
      { includeCsrf: false },
    );
    assert(selfProj.status === 200 && selfProj.json?.result?.self?.submission_id, 'C02_SELF missing submission_id');
    applicantSubId = selfProj.json.result.self.submission_id;
    console.log('DEV28_CRITERION_02=PASS');

    // =========================================================================
    // CRITERION 03: Future/Inactive Mapping, v2+ Active Mapping & Historical Preservation
    // =========================================================================
    setStep('C03_CAMPAIGN_MAPPING');
    const nowSecs = Math.floor(Date.now() / 1000);
    const futureMap = await postAttributionEvent(opts.baseUrl, adapterToken, {
      kind: 'CAMPAIGN_MAPPING_PUBLISH',
      tenant_id: 'proj-alpha',
      community_id: 'comm-alpha',
      mapping_id: 'map-alpha',
      effective_at_secs: nowSecs + 7200,
      activate: true,
      routes: [
        {
          route_fingerprint: 'fp-invite-alpha-future',
          observed_invite: 'invite-alpha-future',
          campaign_id: 'camp-alpha-future',
          category_tag: 'member_referral',
        },
      ],
    });
    assert(
      futureMap.status === 200 && futureMap.json?.result?.revision === 2 && futureMap.json?.result?.active === false,
      `C03_FUTURE_MAP expected inactive revision 2, got ${JSON.stringify(futureMap.json)}`,
    );

    const activeMapV3 = await postAttributionEvent(opts.baseUrl, adapterToken, {
      kind: 'CAMPAIGN_MAPPING_PUBLISH',
      tenant_id: 'proj-alpha',
      community_id: 'comm-alpha',
      mapping_id: 'map-alpha',
      activate: true,
      routes: [
        {
          route_fingerprint: 'fp-invite-alpha-tg-01',
          observed_invite: 'invite-alpha-tg-01',
          campaign_id: 'camp-alpha-tg-v3',
          category_tag: 'telegram_channel',
        },
        {
          route_fingerprint: 'fp-invite-alpha-ref-02',
          observed_invite: 'invite-alpha-ref-02',
          campaign_id: 'camp-alpha-ref-v3',
          category_tag: 'member_referral',
        },
      ],
    });
    assert(
      activeMapV3.status === 200 && activeMapV3.json?.result?.revision === 3 && activeMapV3.json?.result?.active === true,
      `C03_ACTIVE_V3 expected active revision 3, got ${JSON.stringify(activeMapV3.json)}`,
    );

    // Historical touch MUST retain campaign_revision === 1 & camp-alpha-tg-v1
    const srcReadBefore = await applicantPage.browserContractCall(
      'CR-05.source.read.v1',
      { request_id: randId('req'), scope: alphaScope, input: { submission_id: applicantSubId } },
      { includeCsrf: false },
    );
    assert(
      srcReadBefore.status === 200
        && srcReadBefore.json?.result?.observed_campaign_id === 'camp-alpha-tg-v1'
        && srcReadBefore.json?.result?.quality === 'OBSERVED'
        && srcReadBefore.json?.result?.answer?.choice_id === 'ch-telegram-channel',
      `C03_SRC_READ mismatch: status=${srcReadBefore.status} body=${JSON.stringify(srcReadBefore.json)}`,
    );
    console.log('DEV28_CRITERION_03=PASS');

    // =========================================================================
    // CRITERION 04: First/Last Touch, Ignored App Open, Confirmed Reentry & REUSED_FORM
    // PNGs: 03_first_last_touch.png, 04_confirmed_reentry.png
    // =========================================================================
    setStep('C04_REENTRY_TOUCH');
    // App open & duplicate initial present MUST NOT increment generation
    const appOpenEv = await postAttributionEvent(opts.baseUrl, adapterToken, {
      kind: 'REENTRY_OBSERVATION',
      tenant_id: 'proj-alpha',
      community_id: 'comm-alpha',
      subject_id: 'subj-dev25-applicant',
      event_kind: 'APP_OPEN_IGNORED',
    });
    assert(
      appOpenEv.status === 200 && appOpenEv.json?.result?.entry_generation === 1 && appOpenEv.json?.result?.mutated === false,
      `C04_APP_OPEN expected gen=1 mutated=false, got ${JSON.stringify(appOpenEv.json)}`,
    );
    const dupInitEv = await postAttributionEvent(opts.baseUrl, adapterToken, {
      kind: 'REENTRY_OBSERVATION',
      tenant_id: 'proj-alpha',
      community_id: 'comm-alpha',
      subject_id: 'subj-dev25-applicant',
      event_kind: 'INITIAL_PRESENT',
      dedup_key: 'gen-init-applicant-alpha-1',
    });
    assert(
      dupInitEv.status === 200 && dupInitEv.json?.result?.entry_generation === 1,
      `C04_DUP_INIT expected gen=1, got ${JSON.stringify(dupInitEv.json)}`,
    );

    // Trusted LEFT_ABSENT -> REENTER_PRESENT with v3 campaign route -> gen=2, first_touch preserved, last_touch updated
    const leftEv = await postAttributionEvent(opts.baseUrl, adapterToken, {
      kind: 'REENTRY_OBSERVATION',
      tenant_id: 'proj-alpha',
      community_id: 'comm-alpha',
      subject_id: 'subj-dev25-applicant',
      event_kind: 'LEFT_ABSENT',
      dedup_key: 'gen-left-applicant-alpha-1',
    });
    assert(leftEv.status === 200, `C04_LEFT_ABSENT failed: ${leftEv.status}`);

    const reenterEv = await postAttributionEvent(opts.baseUrl, adapterToken, {
      kind: 'REENTRY_OBSERVATION',
      tenant_id: 'proj-alpha',
      community_id: 'comm-alpha',
      subject_id: 'subj-dev25-applicant',
      event_kind: 'REENTER_PRESENT',
      dedup_key: 'gen-reenter-applicant-alpha-2',
      observed_invite: 'invite-alpha-ref-02',
      observed_synthetic: true,
    });
    assert(
      reenterEv.status === 200 && reenterEv.json?.result?.entry_generation === 2 && reenterEv.json?.result?.mutated === true,
      `C04_REENTER expected gen=2 mutated=true, got ${JSON.stringify(reenterEv.json)}`,
    );

    // Refresh OnboardingStatusView & verify first_touch / last_touch / confirmed_entry_generation=2
    const projAfterReentry = await applicantPage.browserContractCall(
      'CR-04.onboarding.projection.v1',
      { request_id: randId('req'), scope: alphaScope, input: { community_id: 'comm-alpha', view: 'SELF' } },
      { includeCsrf: false },
    );
    const selfRe = projAfterReentry.json?.result?.self;
    assert(
      projAfterReentry.status === 200
        && selfRe?.confirmed_entry_generation === 2
        && selfRe?.first_touch?.campaign_id === 'camp-alpha-tg-v1'
        && selfRe?.first_touch?.campaign_revision === 1
        && selfRe?.last_touch?.campaign_id === 'camp-alpha-ref-v3'
        && selfRe?.last_touch?.campaign_revision === 3
        && Array.isArray(selfRe?.touch_history) && selfRe.touch_history.length >= 2,
      `C04_PROJ_REENTRY mismatch: ${JSON.stringify(selfRe)}`,
    );

    await applicantPage.navigate('/app/onboarding');
    await applicantPage.waitForSelector('[data-testid="onboarding-workspace-view"]');
    await applicantPage.selectOptionWhenPresent('[data-testid="onb-ws-community-select"]', 'comm-alpha');
    await applicantPage.clickWhenEnabled('[data-testid="onb-ws-step-status"]');
    await applicantPage.waitForSelector('[data-testid="onb-status-view"]');
    await applicantPage.waitForSelector('[data-testid="touch-first-card"]');
    await applicantPage.waitForSelector('[data-testid="touch-last-card"]');
    await applicantPage.waitForSelector('[data-testid="reentry-generation-badge"]');
    await applicantPage.waitForSelector('[data-testid="source-read-panel"]');

    const m03 = await applicantPage.scrollBelowHeader('[data-testid="touch-first-card"]', { extraGap: 10 });
    await applicantPage.captureScreenshot('03_first_last_touch.png', 320, 320);

    await applicantPage.scrollBelowHeader('[data-testid="touch-history-list"]', {
      extraGap: 16,
      minDeltaFromY: m03.afterY,
    });
    await applicantPage.captureScreenshot('04_confirmed_reentry.png', 320, 320);

    // Verify REUSED_FORM branch via applicant_2 on comm-alpha (keeps applicant's own submission non-reused for C05/C06!)
    const app2Page = await browser.newIsolatedPage(opts.baseUrl, opts.screenshotDir, { width: 390, height: 844 }, capturedHashes);
    try {
      await app2Page.loginSyntheticApi('applicant_2');
      await postAttributionEvent(opts.baseUrl, adapterToken, {
        kind: 'REENTRY_OBSERVATION',
        tenant_id: 'proj-alpha',
        community_id: 'comm-alpha',
        subject_id: 'sub-applicant-2',
        event_kind: 'INITIAL_PRESENT',
        dedup_key: 'gen-init-app2-alpha-1',
      });
      const st1 = await app2Page.browserContractCall('CR-04.onboarding.start.v1', {
        request_id: randId('req'),
        idempotency_key: randId('idem'),
        expected_version: 1,
        scope: alphaScope,
        input: { community_id: 'comm-alpha' },
      });
      assert(st1.status === 200 && st1.json?.result?.submission_id, `C04_APP2_START1 failed: ${st1.status}`);
      const app2Sub1 = st1.json.result.submission_id;
      const sub1 = await app2Page.browserContractCall('CR-05.source.submit.v1', {
        request_id: randId('req'),
        idempotency_key: randId('idem'),
        expected_version: Number(st1.json.result.version || 1),
        scope: alphaScope,
        input: {
          submission_id: app2Sub1,
          form_version: Number(st1.json.result.form_version || 1),
          answer: { choice_id: 'ch-telegram-channel' },
          rules_version: 1,
          accepted_rules: true,
        },
      });
      assert(sub1.status === 200 && sub1.json?.result?.state === 'SUBMITTED', `C04_APP2_SUBMIT1 failed: ${sub1.status}`);

      await postAttributionEvent(opts.baseUrl, adapterToken, {
        kind: 'REENTRY_OBSERVATION',
        tenant_id: 'proj-alpha',
        community_id: 'comm-alpha',
        subject_id: 'sub-applicant-2',
        event_kind: 'LEFT_ABSENT',
        dedup_key: 'gen-left-app2-alpha-1',
      });
      await postAttributionEvent(opts.baseUrl, adapterToken, {
        kind: 'REENTRY_OBSERVATION',
        tenant_id: 'proj-alpha',
        community_id: 'comm-alpha',
        subject_id: 'sub-applicant-2',
        event_kind: 'REENTER_PRESENT',
        dedup_key: 'gen-reenter-app2-alpha-2',
      });

      const st2 = await app2Page.browserContractCall('CR-04.onboarding.start.v1', {
        request_id: randId('req'),
        idempotency_key: randId('idem'),
        expected_version: 1,
        scope: alphaScope,
        input: { community_id: 'comm-alpha' },
      });
      assert(
        st2.status === 200
          && st2.json?.result?.version === 1
          && st2.json?.result?.state === 'SUBMITTED'
          && st2.json?.result?.next_action === 'NONE'
          && st2.json?.result?.submission_id !== app2Sub1,
        `C04_REUSED_FORM start2 mismatch: status=${st2.status} body=${JSON.stringify(st2.json)}`,
      );
      const app2Proj = await app2Page.browserContractCall(
        'CR-04.onboarding.projection.v1',
        { request_id: randId('req'), scope: alphaScope, input: { community_id: 'comm-alpha', view: 'SELF' } },
        { includeCsrf: false },
      );
      assert(
        app2Proj.status === 200 && app2Proj.json?.result?.self?.reused_from_submission_id === app2Sub1,
        `C04_REUSED_FORM projection missing reused_from_submission_id=${app2Sub1}: ${JSON.stringify(app2Proj.json?.result?.self)}`,
      );
    } finally {
      await app2Page.close();
    }
    console.log('DEV28_CRITERION_04=PASS');

    // =========================================================================
    // CRITERION 05: Source Read & Versioned Correction + CAS Conflict
    // PNGs: 05_source_answer_read.png, 06_source_correction_form.png, 07_source_correction_saved.png
    // =========================================================================
    setStep('C05_SOURCE_CORRECTION');
    await applicantPage.waitForSelector('[data-testid="source-read-panel"]');
    await applicantPage.waitForSelector('[data-testid="source-read-quality-badge"]');
    await applicantPage.scrollBelowHeader('[data-testid="source-read-panel"]', { extraGap: 12 });
    await applicantPage.captureScreenshot('05_source_answer_read.png', 320, 320);

    await applicantPage.clickWhenEnabled('[data-testid="source-correct-open-btn"]');
    await applicantPage.waitForSelector('[data-testid="source-correct-form"]');
    await applicantPage.waitForSelector('[data-testid="source-correct-choice-ch-friend-referral"]');
    await applicantPage.scrollBelowHeader('[data-testid="source-correct-form"]', { extraGap: 12 });
    await applicantPage.captureScreenshot('06_source_correction_form.png', 320, 320);

    await applicantPage.clickWhenEnabled('[data-testid="source-correct-choice-ch-friend-referral"]');
    await applicantPage.clickWhenEnabled('[data-testid="source-correct-submit-btn"]');
    await applicantPage.waitForSelector('[data-testid="source-correct-saved-banner"]');
    await applicantPage.waitForSelector('[data-testid="source-correction-status-badge"]');
    await applicantPage.scrollBelowHeader('[data-testid="source-correct-saved-banner"]', { extraGap: 12 });
    await applicantPage.captureScreenshot('07_source_correction_saved.png', 320, 320);

    // Verify CAS VERSION_CONFLICT on stale expected_version=1
    const staleCorr = await applicantPage.browserContractCall(
      'CR-13.submission.correct.v1',
      {
        request_id: randId('req'),
        idempotency_key: randId('idem'),
        expected_version: 1,
        scope: alphaScope,
        input: {
          submission_id: applicantSubId,
          answer: { choice_id: 'ch-unknown' },
          reason_code: 'STALE_CAS_CHECK',
        },
      },
      { expectError: true },
    );
    assert(
      staleCorr.status === 409 && staleCorr.json?.code === 'VERSION_CONFLICT',
      `C05_CAS expected 409 VERSION_CONFLICT, got status=${staleCorr.status} code=${staleCorr.json?.code || 'NONE'}`,
    );

    // Verify CR-05.source.read.v1 reflects corrected answer + CONFLICT quality + preserved observed campaign/first_touch
    const srcReadAfter = await applicantPage.browserContractCall(
      'CR-05.source.read.v1',
      { request_id: randId('req'), scope: alphaScope, input: { submission_id: applicantSubId } },
      { includeCsrf: false },
    );
    assert(
      srcReadAfter.status === 200
        && srcReadAfter.json?.result?.answer?.choice_id === 'ch-friend-referral'
        && srcReadAfter.json?.result?.observed_campaign_id === 'camp-alpha-tg-v1'
        && srcReadAfter.json?.result?.quality === 'CONFLICT',
      `C05_POST_READ mismatch: ${JSON.stringify(srcReadAfter.json)}`,
    );
    const projAfterCorr = await applicantPage.browserContractCall(
      'CR-04.onboarding.projection.v1',
      { request_id: randId('req'), scope: alphaScope, input: { community_id: 'comm-alpha', view: 'SELF' } },
      { includeCsrf: false },
    );
    assert(
      projAfterCorr.status === 200
        && projAfterCorr.json?.result?.self?.first_touch?.campaign_id === 'camp-alpha-tg-v1'
        && projAfterCorr.json?.result?.self?.first_touch?.evidence_id === firstEvidenceId,
      `C05_FIRST_TOUCH mutated after correction: ${JSON.stringify(projAfterCorr.json?.result?.self?.first_touch)}`,
    );
    console.log('DEV28_CRITERION_05=PASS');

    // =========================================================================
    // CRITERION 06: Submission Deletion, Privacy Watermark & Restore Barrier
    // PNGs: 08_source_delete_confirmation.png, 09_source_deleted_status.png
    // =========================================================================
    setStep('C06_SOURCE_DELETE');
    await applicantPage.clickWhenEnabled('[data-testid="source-delete-open-btn"]');
    await applicantPage.waitForSelector('[data-testid="source-delete-confirm-dialog"]');
    await applicantPage.captureScreenshot('08_source_delete_confirmation.png', 320, 320);

    applicantPage.allowExpectedNetworkErrors = true;
    try {
      await applicantPage.clickWhenEnabled('[data-testid="source-delete-confirm-btn"]');
      await applicantPage.waitForSelector('[data-testid="source-delete-status-banner"]');
    } finally {
      applicantPage.allowExpectedNetworkErrors = false;
    }
    await applicantPage.scrollBelowHeader('[data-testid="source-delete-status-banner"]', { extraGap: 12 });
    await applicantPage.captureScreenshot('09_source_deleted_status.png', 320, 320);

    // CR-05.source.read.v1 MUST immediately deny deleted submission with 404
    const readDeleted = await applicantPage.browserContractCall(
      'CR-05.source.read.v1',
      { request_id: randId('req'), scope: alphaScope, input: { submission_id: applicantSubId } },
      { includeCsrf: false, expectError: true },
    );
    assert(
      readDeleted.status === 404,
      `C06_READ_DELETED expected 404, got status=${readDeleted.status} code=${readDeleted.json?.code || 'NONE'}`,
    );

    const projDeleted = await applicantPage.browserContractCall(
      'CR-04.onboarding.projection.v1',
      { request_id: randId('req'), scope: alphaScope, input: { community_id: 'comm-alpha', view: 'SELF' } },
      { includeCsrf: false },
    );
    const selfDel = projDeleted.json?.result?.self;
    assert(
      projDeleted.status === 200
        && selfDel?.answer === null
        && (selfDel?.deletion_state === 'DELETION_PENDING' || selfDel?.deletion_state === 'DELETED')
        && typeof selfDel?.correction_id === 'string' && selfDel.correction_id.length > 0,
      `C06_PROJ_DELETED mismatch: ${JSON.stringify(selfDel)}`,
    );
    applicantDeleteCorrId = selfDel.correction_id;

    // CR-13.correction.read.v1 MUST honestly report APPLYING + ["restore_barrier"] until confirmed
    const corrApplying = await applicantPage.browserContractCall(
      'CR-13.correction.read.v1',
      { request_id: randId('req'), scope: alphaScope, input: { correction_id: applicantDeleteCorrId } },
      { includeCsrf: false },
    );
    assert(
      corrApplying.status === 200
        && corrApplying.json?.result?.state === 'APPLYING'
        && Array.isArray(corrApplying.json?.result?.remaining_projections)
        && corrApplying.json.result.remaining_projections.includes('restore_barrier'),
      `C06_CORR_APPLYING mismatch: ${JSON.stringify(corrApplying.json)}`,
    );

    // Confirm synthetic restore barrier -> CR-13.correction.read.v1 transitions to CONFIRMED + []
    const confirmBarrier = await postAttributionEvent(opts.baseUrl, adapterToken, {
      kind: 'CONFIRM_RESTORE_BARRIER',
      correction_id: applicantDeleteCorrId,
    });
    assert(confirmBarrier.status === 200, `C06_CONFIRM_BARRIER failed: ${confirmBarrier.status}`);

    const corrConfirmed = await applicantPage.browserContractCall(
      'CR-13.correction.read.v1',
      { request_id: randId('req'), scope: alphaScope, input: { correction_id: applicantDeleteCorrId } },
      { includeCsrf: false },
    );
    assert(
      corrConfirmed.status === 200
        && corrConfirmed.json?.result?.state === 'CONFIRMED'
        && Array.isArray(corrConfirmed.json?.result?.remaining_projections)
        && corrConfirmed.json.result.remaining_projections.length === 0,
      `C06_CORR_CONFIRMED mismatch: ${JSON.stringify(corrConfirmed.json)}`,
    );

    await applicantPage.assertCleanRuntime('C02_06_APPLICANT');
    await applicantPage.assertNoSecretOrAnswerLeaks('C02_06_APPLICANT');
    console.log('DEV28_CRITERION_06=PASS');
  } finally {
    await applicantPage.close();
  }

  // =========================================================================
  // CRITERION 07 & 08: Control Cohort 10/7/4 & 1/3, Recalc, Cursor 409, Period/Suppressed/Empty
  // PNGs: 10_analytics_overview, 11_analytics_source_groups, 12_analytics_coverage,
  //       13_analytics_period_filter, 14_analytics_suppressed, 15_analytics_empty
  // =========================================================================
  setStep('C07_CONTROL_COHORT');
  const seedRes = await postAttributionEvent(opts.baseUrl, adapterToken, {
    kind: 'SEED_CONTROL_COHORT',
    tenant_id: 'proj-alpha',
  });
  assert(
    seedRes.status === 200
      && seedRes.json?.result?.seeded === true
      && seedRes.json?.result?.comm_analytics_episodes === 12
      && seedRes.json?.result?.comm_analytics_submitted === 10
      && seedRes.json?.result?.comm_analytics_reentries === 3
      && seedRes.json?.result?.comm_small_submitted === 2
      && seedRes.json?.result?.comm_empty_submitted === 0
      && seedRes.json?.result?.dedup_5x_inserted_count === 1,
    `C07_SEED_COHORT failed: status=${seedRes.status} body=${JSON.stringify(seedRes.json)}`,
  );
  const windowFrom = String(seedRes.json.result.window_from);
  const windowTo = String(seedRes.json.result.window_to);
  const cohortAsOf = String(seedRes.json.result.as_of);

  const ownerPage = await browser.newIsolatedPage(opts.baseUrl, opts.screenshotDir, { width: 390, height: 844 }, capturedHashes);
  try {
    await ownerPage.loginPersona('owner', 'home-owner');
    await ownerPage.clickWhenEnabled('[data-testid="nav-analytics"]');
    await ownerPage.waitForSelector('[data-testid="analytics-view"]');
    await ownerPage.selectOptionWhenPresent('[data-testid="analytics-community-select"]', 'comm-analytics');
    await ownerPage.waitForSelector('[data-testid="analytics-kpi-completion"]');
    await ownerPage.waitForSelector('[data-testid="analytics-source-groups-list"]');
    await ownerPage.waitForSelector('[data-testid="analytics-coverage-observed"]');

    // Verify canonical closed CR-05.analytics.read.v1 (with page.limit=2 for cursor snapshot check)
    const anPage1 = await ownerPage.browserContractCall(
      'CR-05.analytics.read.v1',
      {
        request_id: randId('req'),
        scope: { kind: 'TENANT', tenant_id: 'proj-alpha', resource_id: 'comm-analytics' },
        input: { from: windowFrom, to: windowTo, as_of: cohortAsOf, page: { limit: 2 } },
      },
      { includeCsrf: false },
    );
    assert(anPage1.status === 200 && anPage1.json?.result, `C07_AN_PAGE1 failed: ${anPage1.status}`);
    const r1 = anPage1.json.result;
    assert(
      r1.eligible_count === 12
        && r1.answered_count === 10
        && r1.suppressed === false
        && r1.population === 'FIRST_ADMISSION_ATTEMPT_COHORT'
        && typeof r1.next_cursor === 'string' && r1.next_cursor.length > 0,
      `C07_AN_PAGE1 vector mismatch: ${JSON.stringify(r1)}`,
    );
    const staleCursor = r1.next_cursor;

    // Verify full companion ANALYTICS projection (10/12, 7/10, 4/10, 1/3 + 7 excluded, 3/15, v1 vs v2 unmerged)
    const anProj = await ownerPage.browserContractCall(
      'CR-04.onboarding.projection.v1',
      {
        request_id: randId('req'),
        scope: alphaScope,
        input: {
          view: 'ANALYTICS',
          community_id: 'comm-analytics',
          from: windowFrom,
          to: windowTo,
          as_of: cohortAsOf,
        },
      },
      { includeCsrf: false },
    );
    assert(anProj.status === 200 && anProj.json?.result?.analytics, `C07_AN_PROJ failed: ${anProj.status}`);
    const an = anProj.json.result.analytics;
    assert(an.eligible_count === 12 && an.answered_count === 10, `C07 completion mismatch: ${an.answered_count}/${an.eligible_count}`);
    assert(an.observed_coverage?.numerator === 7 && an.observed_coverage?.denominator === 10, `C07 observed mismatch: ${JSON.stringify(an.observed_coverage)}`);
    assert(an.campaign_coverage?.numerator === 4 && an.campaign_coverage?.denominator === 10, `C07 campaign mismatch: ${JSON.stringify(an.campaign_coverage)}`);
    assert(
      an.discrepancy_rate?.numerator === 1
        && an.discrepancy_rate?.denominator === 3
        && an.discrepancy_rate?.excluded_non_comparable_count === 7,
      `C07 discrepancy mismatch: ${JSON.stringify(an.discrepancy_rate)}`,
    );
    assert(
      an.confirmed_reentry_rate?.numerator === 3 && an.confirmed_reentry_rate?.denominator === 15,
      `C07 reentry mismatch: ${JSON.stringify(an.confirmed_reentry_rate)}`,
    );
    const formVers = new Set((an.source_groups || []).map((g) => g.form_version));
    assert(formVers.has(1) && formVers.has(2), `C07 expected unmerged form versions v1 & v2, got ${JSON.stringify([...formVers])}`);
    assert(
      (an.source_groups || []).every((g) => g.meaning_source === 'FROZEN_FORM_VERSION_NO_INFERRED_MERGE'),
      'C07 meaning_source mismatch',
    );
    const suppressedGroups = (an.source_groups || []).filter((g) => g.suppressed);
    assert(
      suppressedGroups.length >= 1,
      `C07_B28_01 expected >= 1 suppressed source_group on comm-analytics, got ${suppressedGroups.length}`,
    );
    for (const g of suppressedGroups) {
      assert(
        g.choice_id === null
          && g.choice_label === null
          && g.campaign_id === null
          && g.campaign_revision === null
          && g.completed_count === 0
          && g.unknown_count === 0,
        `C07_B28_01 suppressed source_group leaked identifying fields or counts: ${JSON.stringify(g)}`,
      );
    }

    // Capture 10_analytics_overview, 11_analytics_source_groups, 12_analytics_coverage distinctly below header
    const m10 = await ownerPage.scrollBelowHeader('[data-testid="analytics-kpi-completion"]', { extraGap: 10 });
    await ownerPage.captureScreenshot('10_analytics_overview.png', 320, 320);

    const m11 = await ownerPage.scrollBelowHeader('[data-testid="analytics-source-groups-list"]', {
      extraGap: 12,
      minDeltaFromY: m10.afterY,
    });
    await ownerPage.captureScreenshot('11_analytics_source_groups.png', 320, 320);

    await ownerPage.scrollBelowHeader('[data-testid="analytics-coverage-observed"]', {
      extraGap: 12,
      minDeltaFromY: m11.afterY,
    });
    await ownerPage.captureScreenshot('12_analytics_coverage.png', 320, 320);

    // Apply real correction + deletion on cohort via privacy_agent -> verify live recalc + stale cursor 409 VERSION_CONFLICT
    const privacyPage = await browser.newIsolatedPage(opts.baseUrl, opts.screenshotDir, { width: 390, height: 844 }, capturedHashes);
    let postCorrDiscrepancy = '';
    let postDelAnswered = -1;
    let cursorStaleStatus = 0;
    try {
      await privacyPage.loginSyntheticApi('privacy_agent');

      // Correct sub-ctrl-01 (seeded submitted at version=2; observed=telegram_channel, self=ch-tg -> ch-yt) => discrepancy 1/3 -> 2/3
      const cohortCorr = await privacyPage.browserContractCall('CR-13.submission.correct.v1', {
        request_id: randId('req'),
        idempotency_key: randId('idem'),
        expected_version: 2,
        scope: alphaScope,
        input: {
          submission_id: 'sub-ctrl-01',
          answer: { choice_id: 'ch-yt' },
          reason_code: 'COHORT_RECALC_TEST',
        },
      });
      assert(
        cohortCorr.status === 200 && cohortCorr.json?.result?.state === 'CORRECTED' && cohortCorr.json?.result?.version === 3,
        `C07_COHORT_CORR failed: status=${cohortCorr.status} body=${JSON.stringify(cohortCorr.json)}`,
      );

      // Stale cursor from before watermark bump MUST fail with 409 VERSION_CONFLICT!
      const stalePage2 = await ownerPage.browserContractCall(
        'CR-05.analytics.read.v1',
        {
          request_id: randId('req'),
          scope: { kind: 'TENANT', tenant_id: 'proj-alpha', resource_id: 'comm-analytics' },
          input: { from: windowFrom, to: windowTo, as_of: cohortAsOf, page: { limit: 2, cursor: staleCursor } },
        },
        { includeCsrf: false, expectError: true },
      );
      cursorStaleStatus = stalePage2.status;
      assert(
        stalePage2.status === 409 && stalePage2.json?.code === 'VERSION_CONFLICT',
        `C07_STALE_CURSOR expected 409 VERSION_CONFLICT, got status=${stalePage2.status} code=${stalePage2.json?.code || 'NONE'}`,
      );

      const anAfterCorr = await ownerPage.browserContractCall(
        'CR-04.onboarding.projection.v1',
        {
          request_id: randId('req'),
          scope: alphaScope,
          input: {
            view: 'ANALYTICS',
            community_id: 'comm-analytics',
            from: windowFrom,
            to: windowTo,
            as_of: cohortAsOf,
          },
        },
        { includeCsrf: false },
      );
      const discAfter = anAfterCorr.json?.result?.analytics?.discrepancy_rate;
      assert(
        anAfterCorr.status === 200 && discAfter?.numerator === 2 && discAfter?.denominator === 3,
        `C07_RECALC_CORR expected discrepancy 2/3, got ${JSON.stringify(discAfter)}`,
      );
      postCorrDiscrepancy = `${discAfter.numerator}/${discAfter.denominator}`;

      // Delete sub-ctrl-02 (seeded submitted at version=2) -> answered_count drops 10 -> 9, deleted_excluded_count >= 1
      const cohortDel = await privacyPage.browserContractCall('CR-13.submission.delete.v1', {
        request_id: randId('req'),
        idempotency_key: randId('idem'),
        expected_version: 2,
        scope: alphaScope,
        input: {
          submission_id: 'sub-ctrl-02',
          reason_code: 'COHORT_DELETE_TEST',
        },
      });
      assert(
        cohortDel.status === 200 && cohortDel.json?.result?.state === 'DELETION_PENDING',
        `C07_COHORT_DEL failed: status=${cohortDel.status} body=${JSON.stringify(cohortDel.json)}`,
      );

      const anAfterDel = await ownerPage.browserContractCall(
        'CR-04.onboarding.projection.v1',
        {
          request_id: randId('req'),
          scope: alphaScope,
          input: {
            view: 'ANALYTICS',
            community_id: 'comm-analytics',
            from: windowFrom,
            to: windowTo,
            as_of: cohortAsOf,
          },
        },
        { includeCsrf: false },
      );
      const anDel = anAfterDel.json?.result?.analytics;
      assert(
        anAfterDel.status === 200 && anDel?.answered_count === 9 && Number(anDel?.deleted_excluded_count) >= 1,
        `C07_RECALC_DEL expected answered=9 deleted_excluded>=1, got ${JSON.stringify(anDel)}`,
      );
      postDelAnswered = anDel.answered_count;
      assert(
        anDel.discrepancy_rate?.suppressed === true
          && anDel.discrepancy_rate?.numerator === 0
          && anDel.discrepancy_rate?.denominator === 0
          && anDel.discrepancy_rate?.excluded_non_comparable_count === 0,
        `C07_B28_01 post-delete discrepancy_rate must mask excluded_non_comparable_count when suppressed: ${JSON.stringify(anDel.discrepancy_rate)}`,
      );
    } finally {
      await privacyPage.close();
    }

    // Check comm-small suppression & comm-empty zero-denominator via API for metrics vector
    const smallApi = await ownerPage.browserContractCall(
      'CR-05.analytics.read.v1',
      {
        request_id: randId('req'),
        scope: { kind: 'TENANT', tenant_id: 'proj-alpha', resource_id: 'comm-small' },
        input: { from: windowFrom, to: windowTo, as_of: cohortAsOf },
      },
      { includeCsrf: false },
    );
    assert(
      smallApi.status === 200 && smallApi.json?.result?.suppressed === true,
      `C07_SMALL_API expected suppressed=true, got ${JSON.stringify(smallApi.json)}`,
    );
    assert(
      Array.isArray(smallApi.json?.result?.source_groups)
        && smallApi.json.result.source_groups.length === 0
        && (smallApi.json?.result?.next_cursor ?? null) === null,
      `C07_B28_01 top-suppressed comm-small must emit empty source_groups and null next_cursor: ${JSON.stringify(smallApi.json?.result)}`,
    );

    const emptyApi = await ownerPage.browserContractCall(
      'CR-05.analytics.read.v1',
      {
        request_id: randId('req'),
        scope: { kind: 'TENANT', tenant_id: 'proj-alpha', resource_id: 'comm-empty' },
        input: { from: windowFrom, to: windowTo, as_of: cohortAsOf },
      },
      { includeCsrf: false },
    );
    assert(
      emptyApi.status === 200 && emptyApi.json?.result?.eligible_count === 0 && emptyApi.json?.result?.answered_count === 0,
      `C07_EMPTY_API expected 0/0, got ${JSON.stringify(emptyApi.json)}`,
    );

    const metricsVector = {
      population: 'FIRST_ADMISSION_ATTEMPT_COHORT',
      control_cohort: {
        community_id: 'comm-analytics',
        eligible_count: an.eligible_count,
        answered_count: an.answered_count,
        observed_coverage: { numerator: an.observed_coverage.numerator, denominator: an.observed_coverage.denominator },
        campaign_coverage: { numerator: an.campaign_coverage.numerator, denominator: an.campaign_coverage.denominator },
        discrepancy_rate: {
          numerator: an.discrepancy_rate.numerator,
          denominator: an.discrepancy_rate.denominator,
          excluded_non_comparable_count: an.discrepancy_rate.excluded_non_comparable_count,
        },
        confirmed_reentry_rate: {
          numerator: an.confirmed_reentry_rate.numerator,
          denominator: an.confirmed_reentry_rate.denominator,
        },
        unmerged_form_versions: [...formVers].sort((a, b) => a - b),
      },
      dedup_5x_inserted_count: 1,
      post_correction_discrepancy: postCorrDiscrepancy,
      post_delete_answered_count: postDelAnswered,
      cursor_stale_http_status: cursorStaleStatus,
      comm_small_suppressed: true,
      comm_empty_eligible_count: 0,
    };
    console.log(`DEV28_METRICS_VECTOR_JSON=${JSON.stringify(metricsVector)}`);
    console.log('DEV28_CRITERION_07=PASS');

    // =========================================================================
    // CRITERION 08: Period Filter, Small-Group Suppression & Zero-Denominator Empty
    // PNGs: 13_analytics_period_filter.png, 14_analytics_suppressed.png, 15_analytics_empty.png
    // =========================================================================
    setStep('C08_FILTERS_SUPPRESSION_EMPTY');
    await ownerPage.selectOptionWhenPresent('[data-testid="analytics-period-select"]', 'empty_past');
    await ownerPage.waitForCondition(
      `(() => {
        const ps = document.querySelector('[data-testid="analytics-period-select"]');
        const wb = document.querySelector('[data-testid="analytics-watermark-bar"]');
        return Boolean(
          ps && ps.value === 'empty_past' && !ps.disabled
          && !document.querySelector('[data-testid="analytics-loading"]')
          && document.querySelector('[data-testid="analytics-empty-state"]')
          && /2020/.test(wb?.textContent || '')
        );
      })()`,
      'C08 empty_past period filter settled with 2020 watermark',
      15_000,
    );
    const m13 = await ownerPage.scrollBelowHeader('[data-testid="analytics-period-select"]', { extraGap: 10 });
    await ownerPage.captureScreenshot('13_analytics_period_filter.png', 320, 320);

    await ownerPage.selectOptionWhenPresent('[data-testid="analytics-period-select"]', 'cohort_24h');
    await ownerPage.selectOptionWhenPresent('[data-testid="analytics-community-select"]', 'comm-small');
    await ownerPage.waitForCondition(
      `(() => {
        const cs = document.querySelector('[data-testid="analytics-community-select"]');
        const kpi = document.querySelector('[data-testid="analytics-kpi-completion"]');
        const kpiText = kpi?.textContent || '';
        return Boolean(
          cs && cs.value === 'comm-small' && !cs.disabled
          && !document.querySelector('[data-testid="analytics-loading"]')
          && document.querySelector('[data-testid="analytics-suppressed-banner"]')
          && kpi
          && /Скрыто|Hidden/i.test(kpiText)
          && !/\\d+%/.test(kpiText)
        );
      })()`,
      'C08 comm-small suppressed banner & masked KPI settled',
      15_000,
    );
    const smallBannerText = await ownerPage.textOf('[data-testid="analytics-suppressed-banner"]');
    const smallKpiText = await ownerPage.textOf('[data-testid="analytics-kpi-completion"]');
    assert(
      Boolean(smallBannerText && !/\b0(?:\.0+)?%/.test(smallBannerText)),
      `C08_SUPPRESSED leaked 0% on suppressed banner: ${smallBannerText}`,
    );
    if (smallKpiText) {
      assert(
        !/\b0(?:\.0+)?%/.test(smallKpiText),
        `C08_SUPPRESSED leaked 0% on suppressed KPI: ${smallKpiText}`,
      );
    }
    await ownerPage.scrollBelowHeader('[data-testid="analytics-suppressed-banner"]', {
      extraGap: 12,
      minDeltaFromY: m13.afterY,
    });
    await ownerPage.captureScreenshot('14_analytics_suppressed.png', 320, 320);

    await ownerPage.selectOptionWhenPresent('[data-testid="analytics-community-select"]', 'comm-empty');
    await ownerPage.waitForCondition(
      `(() => {
        const cs = document.querySelector('[data-testid="analytics-community-select"]');
        return Boolean(
          cs && cs.value === 'comm-empty' && !cs.disabled
          && !document.querySelector('[data-testid="analytics-loading"]')
          && document.querySelector('[data-testid="analytics-empty-state"]')
        );
      })()`,
      'C08 comm-empty zero-denominator empty state settled',
      15_000,
    );
    const emptyText = await ownerPage.textOf('[data-testid="analytics-empty-state"]');
    assert(
      Boolean(emptyText && /Нет данных|No data/i.test(emptyText) && !/\b0(?:\.0+)?%/.test(emptyText)),
      `C08_EMPTY expected 'Нет данных' without 0%, got: ${emptyText}`,
    );
    await ownerPage.scrollBelowHeader('[data-testid="analytics-empty-state"]', {
      extraGap: 12,
      minDeltaFromY: m13.afterY,
    });
    await ownerPage.captureScreenshot('15_analytics_empty.png', 320, 320);

    await ownerPage.assertCleanRuntime('C07_08_OWNER');
    await ownerPage.assertNoSecretOrAnswerLeaks('C07_08_OWNER');
    console.log('DEV28_CRITERION_08=PASS');
  } finally {
    await ownerPage.close();
  }

  fs.mkdirSync(path.dirname(opts.stateFile), { recursive: true });
  fs.writeFileSync(
    opts.stateFile,
    JSON.stringify({
      applicantSubId,
      applicantDeleteCorrId,
      cohortDeletedSubId: 'sub-ctrl-02',
      windowFrom,
      windowTo,
      cohortAsOf,
      capturedHashes,
    }),
    { mode: 0o600 },
  );
}

async function runPhase2(browser, opts) {
  setStep('C09_RESTART_AUTHORITY');
  assert(fs.existsSync(opts.stateFile), 'Phase 2 requires state file from Phase 1');
  const persisted = JSON.parse(fs.readFileSync(opts.stateFile, 'utf8'));
  const alphaScope = { kind: 'TENANT', tenant_id: 'proj-alpha' };
  const capturedHashes = { ...(persisted.capturedHashes || {}) };

  // =========================================================================
  // CRITERION 09: PG Durability, Capability Split (source.aggregate.read vs source.answer.read),
  //               Cross-Tenant Isolation & Roadmap Task №25 Label
  // =========================================================================
  const postAppPage = await browser.newIsolatedPage(opts.baseUrl, opts.screenshotDir, { width: 390, height: 844 }, capturedHashes);
  try {
    await postAppPage.loginPersona('applicant', 'home-applicant');

    // Deleted answer MUST remain 404 after Core SIGTERM restart
    const readDelPost = await postAppPage.browserContractCall(
      'CR-05.source.read.v1',
      { request_id: randId('req'), scope: alphaScope, input: { submission_id: persisted.applicantSubId } },
      { includeCsrf: false, expectError: true },
    );
    assert(
      readDelPost.status === 404,
      `C09_DURABLE_DELETE expected 404 after restart, got status=${readDelPost.status}`,
    );

    // Check Roadmap Task №25 label on OnboardingStatusView (and NO erroneous DEV-28 queue wording)
    postAppPage.allowExpectedNetworkErrors = true;
    try {
      await postAppPage.navigate('/app/onboarding');
      await postAppPage.waitForSelector('[data-testid="onboarding-workspace-view"]');
      await postAppPage.selectOptionWhenPresent('[data-testid="onb-ws-community-select"]', 'comm-alpha');
      await postAppPage.clickWhenEnabled('[data-testid="onb-ws-step-status"]');
      await postAppPage.waitForSelector('[data-testid="onb-status-view"]');
      await postAppPage.waitForSelector('[data-testid="onb-status-decision-badge"]');
    } finally {
      postAppPage.allowExpectedNetworkErrors = false;
    }
    const statusText = await postAppPage.textOf('[data-testid="onb-status-view"]');
    assert(
      Boolean(statusText && /Task\s*№?25|Задач[аеи](?:\s+дорожной\s+карты)?\s*№?\s*25|Roadmap Task №25/i.test(statusText)),
      `C09_ROADMAP_LABEL missing Roadmap Task №25 on OnboardingStatusView: ${String(statusText).slice(0, 260)}`,
    );
    assert(!/DEV-28/.test(statusText || ''), `C09_ROADMAP_LABEL stale DEV-28 reference found on OnboardingStatusView`);

    // Applicant MUST be denied CR-05.analytics.read.v1 (403) and see analytics-forbidden-state on /app/analytics
    const appAnDeny = await postAppPage.browserContractCall(
      'CR-05.analytics.read.v1',
      {
        request_id: randId('req'),
        scope: { kind: 'TENANT', tenant_id: 'proj-alpha', resource_id: 'comm-analytics' },
        input: { from: persisted.windowFrom, to: persisted.windowTo, as_of: persisted.cohortAsOf },
      },
      { includeCsrf: false, expectError: true },
    );
    assert(appAnDeny.status === 403, `C09_APP_ANALYTICS_DENY expected 403, got ${appAnDeny.status}`);

    postAppPage.allowExpectedNetworkErrors = true;
    try {
      await postAppPage.navigate('/app/analytics');
      await postAppPage.waitForSelector('[data-testid="analytics-forbidden-state"]');
    } finally {
      postAppPage.allowExpectedNetworkErrors = false;
    }

    await postAppPage.assertCleanRuntime('C09_APPLICANT');
    await postAppPage.assertNoSecretOrAnswerLeaks('C09_APPLICANT');
  } finally {
    await postAppPage.close();
  }

  // analytics_only_admin: has source.aggregate.read (200 on analytics, durable answered=9) -> DENIED 403 on CR-05.source.read.v1!
  const analystPage = await browser.newIsolatedPage(opts.baseUrl, opts.screenshotDir, { width: 390, height: 844 }, capturedHashes);
  try {
    await analystPage.loginSyntheticApi('analytics_only_admin');
    const analystOk = await analystPage.browserContractCall(
      'CR-05.analytics.read.v1',
      {
        request_id: randId('req'),
        scope: { kind: 'TENANT', tenant_id: 'proj-alpha', resource_id: 'comm-analytics' },
        input: { from: persisted.windowFrom, to: persisted.windowTo, as_of: persisted.cohortAsOf },
      },
      { includeCsrf: false },
    );
    assert(
      analystOk.status === 200 && analystOk.json?.result?.answered_count === 9,
      `C09_ANALYST_OK expected 200 answered=9 after restart, got status=${analystOk.status} body=${JSON.stringify(analystOk.json)}`,
    );

    const analystSrcDeny = await analystPage.browserContractCall(
      'CR-05.source.read.v1',
      { request_id: randId('req'), scope: alphaScope, input: { submission_id: 'sub-ctrl-01' } },
      { includeCsrf: false, expectError: true },
    );
    assert(
      analystSrcDeny.status === 403,
      `C09_ANALYST_CAP_SPLIT expected 403 on CR-05.source.read.v1, got status=${analystSrcDeny.status} code=${analystSrcDeny.json?.code || 'NONE'}`,
    );

    await analystPage.assertCleanRuntime('C09_ANALYST');
    await analystPage.assertNoSecretOrAnswerLeaks('C09_ANALYST');
  } finally {
    await analystPage.close();
  }

  // foreign_owner: strictly isolated from proj-alpha analytics & source answers
  const foreignPage = await browser.newIsolatedPage(opts.baseUrl, opts.screenshotDir, { width: 390, height: 844 }, capturedHashes);
  try {
    await foreignPage.loginPersona('foreign_owner', 'home-owner');
    const foreignAn = await foreignPage.browserContractCall(
      'CR-05.analytics.read.v1',
      {
        request_id: randId('req'),
        scope: { kind: 'TENANT', tenant_id: 'proj-alpha', resource_id: 'comm-analytics' },
        input: { from: persisted.windowFrom, to: persisted.windowTo, as_of: persisted.cohortAsOf },
      },
      { includeCsrf: false, expectError: true },
    );
    assert(
      foreignAn.status === 403 || foreignAn.status === 404,
      `C09_FOREIGN_AN expected 403/404, got ${foreignAn.status}`,
    );
    const foreignSrc = await foreignPage.browserContractCall(
      'CR-05.source.read.v1',
      { request_id: randId('req'), scope: alphaScope, input: { submission_id: 'sub-ctrl-01' } },
      { includeCsrf: false, expectError: true },
    );
    assert(
      foreignSrc.status === 403 || foreignSrc.status === 404,
      `C09_FOREIGN_SRC expected 403/404, got ${foreignSrc.status}`,
    );
    await foreignPage.assertCleanRuntime('C09_FOREIGN');
  } finally {
    await foreignPage.close();
  }
  console.log('DEV28_CRITERION_09=PASS');

  // =========================================================================
  // CRITERION 10: Responsive (320px, 1280px), EN Locale, A11y, Offline & 18 Distinct PNGs
  // PNGs: 16_mobile_320px.png, 17_desktop_analytics.png, 18_analytics_english.png
  // =========================================================================
  setStep('C10_RESPONSIVE_A11Y_EN');
  const respPage = await browser.newIsolatedPage(opts.baseUrl, opts.screenshotDir, { width: 390, height: 844 }, capturedHashes);
  try {
    await respPage.loginPersona('owner', 'home-owner');
    await respPage.clickWhenEnabled('[data-testid="nav-analytics"]');
    await respPage.waitForSelector('[data-testid="analytics-view"]');
    await respPage.selectOptionWhenPresent('[data-testid="analytics-community-select"]', 'comm-analytics');
    await respPage.waitForCondition(
      `(() => {
        const sel = document.querySelector('[data-testid="analytics-community-select"]');
        return Boolean(
          sel && sel.value === 'comm-analytics' && !sel.disabled
          && !document.querySelector('[data-testid="analytics-loading"]')
          && document.querySelector('[data-testid="analytics-kpi-completion"]')
        );
      })()`,
      'C10 comm-analytics settled with analytics-kpi-completion',
      15_000,
    );

    // 16_mobile_320px.png at 320x640 (zero horizontal overflow, >=44px touch targets)
    await respPage.setViewport(320, 640);
    await sleep(120);
    await respPage.assertNoHorizontalOverflow('C10_320PX');
    await respPage.assertTouchTargets('C10_320PX');
    await respPage.scrollBelowHeader('[data-testid="analytics-kpi-completion"]', { extraGap: 10 });
    await respPage.captureScreenshot('16_mobile_320px.png', 320, 320);

    // 17_desktop_analytics.png at 1280x800 + keyboard Tab traversal + prefers-reduced-motion
    await respPage.setViewport(1280, 800);
    await sleep(140);
    await respPage.assertNoHorizontalOverflow('C10_DESKTOP');
    await respPage.send('Emulation.setEmulatedMedia', {
      features: [{ name: 'prefers-reduced-motion', value: 'reduce' }],
    });
    const reducedOk = await respPage.evalJs(`window.matchMedia('(prefers-reduced-motion: reduce)').matches`);
    assert(reducedOk, 'C10_REDUCED_MOTION matchMedia failed');

    // Keyboard Tab traversal across interactive controls
    await respPage.evalJs(`document.body.focus()`);
    const focusedTags = [];
    for (let i = 0; i < 6; i += 1) {
      await respPage.send('Input.dispatchKeyEvent', { type: 'keyDown', key: 'Tab', code: 'Tab', windowsVirtualKeyCode: 9 });
      await respPage.send('Input.dispatchKeyEvent', { type: 'keyUp', key: 'Tab', code: 'Tab', windowsVirtualKeyCode: 9 });
      const active = await respPage.evalJs(`document.activeElement?.getAttribute('data-testid') || document.activeElement?.tagName || ''`);
      if (active) focusedTags.push(active);
    }
    assert(new Set(focusedTags).size >= 2, `C10_TAB_FOCUS did not traverse controls: ${JSON.stringify(focusedTags)}`);

    await respPage.evalJs(`window.scrollTo(0, 0)`);
    await sleep(120);
    await respPage.captureScreenshot('17_desktop_analytics.png', 1200, 600);
    await respPage.send('Emulation.setEmulatedMedia', { features: [] });

    // 18_analytics_english.png at 390x844 in EN locale (zero raw i18n keys, zero Cyrillic leakage in analytics-view)
    await respPage.setViewport(390, 844);
    await sleep(120);
    await respPage.clickWhenEnabled('[data-testid="lang-quick-toggle"]');
    await respPage.waitForCondition(
      `(() => { const t = document.querySelector('[data-testid="analytics-view"]')?.textContent || ''; return /Traffic Sources|Analytics/i.test(t); })()`,
      'EN locale analytics heading',
      10_000,
    );
    await respPage.waitForCondition(
      `(() => { const btn = document.querySelector('[data-testid="lang-quick-toggle"]'); return Boolean(btn && !btn.disabled); })()`,
      'EN locale lang-quick-toggle settled',
      10_000,
    );
    await respPage.clickWhenEnabled('[data-testid="analytics-refresh-btn"]');
    await respPage.waitForCondition(
      `(() => {
        const el = document.querySelector('[data-testid="analytics-view"]');
        const t = el ? (el.textContent || '') : '';
        return Boolean(
          !document.querySelector('[data-testid="analytics-loading"]')
          && document.querySelector('[data-testid="analytics-kpi-completion"]')
          && /Traffic Sources|Analytics/i.test(t)
          && !/[А-Яа-яЁё]/.test(t)
        );
      })()`,
      'EN locale analytics refreshed without Cyrillic',
      10_000,
    );
    await respPage.assertNoRawI18nKeys('C10_EN');
    const enBody = await respPage.textOf('[data-testid="analytics-view"]');
    assert(Boolean(enBody && !/[А-Яа-яЁё]/.test(enBody)), `C10_EN Cyrillic leakage in analytics-view: ${String(enBody).slice(0, 200)}`);
    await respPage.scrollBelowHeader('[data-testid="analytics-kpi-completion"]', { extraGap: 10 });
    await respPage.captureScreenshot('18_analytics_english.png', 320, 320);

    // CDP Offline Banner check
    setStep('C10_OFFLINE');
    respPage.allowExpectedNetworkErrors = true;
    try {
      await respPage.send('Network.emulateNetworkConditions', {
        offline: true,
        latency: 0,
        downloadThroughput: 0,
        uploadThroughput: 0,
      });
      await respPage.clickWhenEnabled('[data-testid="analytics-refresh-btn"]');
      await respPage.waitForSelector('[data-testid="analytics-offline-banner"]', 12_000);
    } finally {
      await respPage.send('Network.emulateNetworkConditions', {
        offline: false,
        latency: 0,
        downloadThroughput: -1,
        uploadThroughput: -1,
      });
      respPage.allowExpectedNetworkErrors = false;
    }

    await respPage.assertCleanRuntime('C10_RESP');
    await respPage.assertNoSecretOrAnswerLeaks('C10_RESP');
  } finally {
    await respPage.close();
  }

  // Strictly assert all 18 PNGs exist with 18 distinct SHA-256 hashes!
  for (const name of REQUIRED_SCREENSHOTS) {
    assert(Boolean(capturedHashes[name]), `C10_PNG_MISSING missing captured hash for ${name}`);
    const full = path.join(opts.screenshotDir, name);
    assert(fs.existsSync(full), `C10_PNG_DISK missing file ${name}`);
  }
  const uniqueCount = new Set(Object.values(capturedHashes)).size;
  assert(
    uniqueCount === 18,
    `C10_PNG_DISTINCT expected 18 distinct SHA-256 hashes, got ${uniqueCount}`,
  );

  console.log('DEV28_CRITERION_10=PASS');
  console.log('TELEGRAM_LIVE_GUI_NOT_RUN=true');
}

async function main() {
  const opts = parseArgs(process.argv);
  const adapterToken = readAdapterToken(opts.adapterSecretFile);
  const chromePath = findChromeBinary(opts.chromeBin);
  const debugPort = await allocateLoopbackPort();
  const userDataDir = path.join(
    path.dirname(opts.stateFile),
    `chrome-profile-p${opts.phase}-${crypto.randomBytes(4).toString('hex')}`,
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
  console.error(`DEV28_BROWSER_FAIL: ${currentStepTag}: ${msg}`);
  process.exit(1);
});
