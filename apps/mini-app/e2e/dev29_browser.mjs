#!/usr/bin/env node
/**
 * DEV-29 Stream 9 Real Headless Chromium CDP End-to-End Harness.
 *
 * Pure Node 22.14.0 ESM (zero npm runtime dependencies) driving real Chromium
 * against a live `--release genezis-core` + signed Mini App bundle + isolated
 * TLS verify-full PostgreSQL (`dev29_core`) across a real `SIGTERM` restart.
 *
 * Covers Criteria C01..C10, all 5 DEV-29 features (FC-ENTRY-STRICT,
 * FC-ENTRY-FLEXIBLE, FC-ENTRY-GUARD, FC-ENTRY-FALLBACK, FC-ENTRY-REMINDER),
 * DEV29_ENTRY_MATRIX_JSON, and all 18 distinct validated clean PNG screenshots.
 */
import fs from 'node:fs';
import path from 'node:path';
import crypto from 'node:crypto';
import net from 'node:net';
import { spawn } from 'node:child_process';

const PNG_MAGIC = Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]);
const DISALLOWED_PNG_CHUNKS = new Set(['tEXt', 'zTXt', 'iTXt']);

const REQUIRED_SCREENSHOTS = [
  '01_entry_policy_strict_mobile.png',
  '02_strict_policy_unsupported_error.png',
  '03_strict_join_request_query.png',
  '04_flexible_policy_onboarding_restriction.png',
  '05_flexible_complete_preserves_manual_sanction.png',
  '06_basic_group_restriction_rejected.png',
  '07_guard_capability_vs_assignment.png',
  '08_guard_query_expired_form_preserved.png',
  '09_guard_rights_lost_degraded.png',
  '10_fallback_bypass_reenter_action.png',
  '11_entry_unavailable_support_only.png',
  '12_channel_vs_discussion_separated.png',
  '13_reminder_scheduled_and_suppressed_24h.png',
  '14_reminder_unknown_gate_and_dm_fallback.png',
  '15_operation_unknown_and_reconcile.png',
  '16_entry_control_mobile_320px.png',
  '17_entry_control_desktop_1280px.png',
  '18_entry_control_english.png',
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
    const eq = name.indexOf('=');
    if (eq > 0) {
      out[name.slice(0, eq)] = name.slice(eq + 1);
      continue;
    }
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
    chromeBin: out['chrome-bin'] || process.env.DEV29_CHROME_BIN || '',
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
    process.env.DEV29_CHROME_BIN,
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
      '--remote-debugging-address=127.0.0.1',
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

  async completeStepUp(prefix) {
    const resetSel = `[data-testid="${prefix}-reset-btn"]`;
    if (await this.exists(resetSel)) {
      await this.clickWhenEnabled(resetSel);
    }
    await this.clickWhenEnabled(`[data-testid="${prefix}-start-btn"]`);
    await this.waitForSelector(`[data-testid="${prefix}-proof-id"]`, 18_000);
    const proofId = await this.textOf(`[data-testid="${prefix}-proof-id"]`);
    assert(Boolean(proofId), `completeStepUp(${prefix}) missing proof id`);
    return proofId;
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
      const targetY = Math.max(0, Math.round(window.scrollY + rect.top - desiredTop));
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
      `loginSyntheticApi(${persona}) synthetic-entry failed: status=${entryRes.status}`,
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
      `loginSyntheticApi(${persona}) session.establish failed: status=${estRes.status}`,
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

  async waitEntrySettled(panelTestId) {
    await this.waitForCondition(
      `(() => !document.querySelector('[data-testid="entry-loading"]') && Boolean(document.querySelector(${JSON.stringify(`[data-testid="${panelTestId}"]`)})))()`,
      `entry settled (${panelTestId})`,
      15_000,
    );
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
        '\\\\b\\\\d{6,}:[A-Za-z0-9_-]{20,}\\\\b',
        'i',
      );
      const secPats = [tokPat, /genezis_session/i, /genezis_csrf/i, /postgres(ql)?:\\/\\//i, /-----BEGIN/i];
      for (const [name, store] of [['localStorage', window.localStorage], ['sessionStorage', window.sessionStorage]]) {
        for (let i = 0; i < store.length; i += 1) {
          const k = store.key(i) || '';
          const v = store.getItem(k) || '';
          if (secPats.some((p) => p.test(k) || p.test(v))) {
            bad.push(name + ':SECRET:' + k);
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
    const metrics = await this.evalJs(`(() => {
      const innerW = window.innerWidth;
      const scrollW = document.documentElement.scrollWidth;
      const selectViolations = [];
      for (const el of document.querySelectorAll('main select, main .select')) {
        const style = window.getComputedStyle(el);
        if (style.display === 'none' || style.visibility === 'hidden') continue;
        const rect = el.getBoundingClientRect();
        if (rect.width === 0 || rect.height === 0) continue;
        const id = el.getAttribute('data-testid') || el.id || el.tagName;
        if (rect.right > innerW + 1) {
          selectViolations.push(id + ':right=' + Math.round(rect.right) + '>innerW=' + innerW);
        }
        const card = el.closest('.card');
        if (card) {
          const cardRect = card.getBoundingClientRect();
          if (rect.right > cardRect.right + 1) {
            selectViolations.push(id + ':right=' + Math.round(rect.right) + '>cardRight=' + Math.round(cardRect.right));
          }
        }
      }
      return { scrollW, innerW, selectViolations };
    })()`);
    assert(
      metrics.scrollW <= metrics.innerW + 1,
      `${label}: horizontal overflow scrollW=${metrics.scrollW} > innerW=${metrics.innerW}`,
    );
    assert(
      Array.isArray(metrics.selectViolations) && metrics.selectViolations.length === 0,
      `${label}: visible select overflowed card/viewport: ${metrics.selectViolations.join(', ')}`,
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
    console.log(`DEV29_SCREENSHOT ${filename} bytes=${info.bytes} dims=${info.width}x${info.height} sha256=${info.sha256}`);
    return info;
  }

  async close() {
    for (const off of this.unsubs) off();
    this.unsubs = [];
    await this.browser.send('Target.closeTarget', { targetId: this.targetId }).catch(() => {});
    await this.browser.send('Target.disposeBrowserContext', { browserContextId: this.browserContextId }).catch(() => {});
  }
}

async function mintDirectStepUpProof(page, scope, intentCommandId, intentTargetId = null) {
  const startInput = {
    intent_id: randId('intent'),
    challenge_id: randId('ch'),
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
  assert(st.status === 200 && st.json?.result?.authorization_url, `stepup start failed: ${st.status}`);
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
  assert(comp.status === 200 && comp.json?.result?.factor_receipt_id, `stepup complete failed: ${comp.status}`);
  const estInput = {
    challenge_id: comp.json.result.challenge_id,
    factor_receipt_id: comp.json.result.factor_receipt_id,
    intent_command_id: intentCommandId,
    require_approval: false,
  };
  if (intentTargetId) {
    estInput.intent_target_id = intentTargetId;
  }
  const est = await page.browserContractCall('CR-14.assurance.establish.v1', {
    request_id: randId('req'),
    scope,
    input: estInput,
    idempotency_key: randId('idem'),
    expected_version: 1,
  });
  assert(est.status === 200 && est.json?.result?.reference_id, `stepup establish failed: ${est.status}`);
  return est.json.result.reference_id;
}

async function runPhase1(browser, opts, adapterToken) {
  console.log(`DEV29_BROWSER_VERSIONS node=${process.version} chrome=${browser.browserVersion}`);
  const alphaScope = { kind: 'TENANT', tenant_id: 'proj-alpha' };
  const alphaPrimaryScope = { kind: 'TENANT', tenant_id: 'proj-alpha', resource_id: 'res-alpha-1' };
  const capturedHashes = {};

  // =========================================================================
  // CRITERION 01: EntryPolicy CRUD, Step-Up, CAS, Idempotency & BasicGroup Reject
  // PNGs: 01_entry_policy_strict_mobile.png, 02_strict_policy_unsupported_error.png
  // =========================================================================
  setStep('C01_POLICY_STRICT');
  const htmlRes = await httpJson(`${opts.baseUrl}/app/`, { method: 'GET' });
  assert(htmlRes.status === 200, `C01_HTML expected 200, got ${htmlRes.status}`);
  const csp = htmlRes.headers.get('content-security-policy') || '';
  assert(csp.includes("default-src 'self'") && !csp.includes('unsafe-eval'), 'C01_CSP invalid');
  const spaRes = await httpJson(`${opts.baseUrl}/app/entry-control`, { method: 'GET' });
  assert(spaRes.status === 200 && (spaRes.headers.get('content-type') || '').includes('text/html'), 'C01_SPA /app/entry-control');
  const vendorRes = await httpJson(`${opts.baseUrl}/app/vendor/telegram-web-app.js`, { method: 'GET' });
  assert(vendorRes.status === 200 && (vendorRes.headers.get('cache-control') || '').includes('immutable'), 'C01_VENDOR');

  const ownerPage = await browser.newIsolatedPage(opts.baseUrl, opts.screenshotDir, { width: 390, height: 844 }, capturedHashes);
  let applicantSubId = '';
  let strictGuardQueryId = '';
  let strictGuardQueryId2 = '';
  let cancelledRemId = '';
  let queuedOpId = '';
  let unknownOpId = '';

  try {
    await ownerPage.loginPersona('owner', 'home-owner');
    const hasTg = await ownerPage.evalJs(`Boolean(window.Telegram && window.Telegram.WebApp)`);
    assert(hasTg, 'C01_BRIDGE vendored Telegram.WebApp missing');

    await ownerPage.waitForSelector('[data-testid="nav-entry-control"]');
    await ownerPage.clickWhenEnabled('[data-testid="nav-entry-control"]');
    await ownerPage.waitForSelector('[data-testid="entry-control-view"]');
    await ownerPage.waitEntrySettled('entry-panel-policy');

    const modeText01 = await ownerPage.textOf('[data-testid="entry-policy-mode-badge"]');
    assert(Boolean(modeText01 && modeText01.includes('STRICT')), `C01 expected STRICT on res-alpha-1, got ${modeText01}`);
    await ownerPage.assertNoHorizontalOverflow('C01_390PX');
    await ownerPage.scrollBelowHeader('[data-testid="entry-panel-policy"]', { extraGap: 10 });
    await ownerPage.captureScreenshot('01_entry_policy_strict_mobile.png', 320, 320);

    // Select res-alpha-basic -> attempt STRICT -> fail-closed 409 STRICT_ENTRY_UNSUPPORTED in UI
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
    await ownerPage.scrollBelowHeader('[data-testid="entry-policy-error-banner"]', { extraGap: 12 });
    await ownerPage.captureScreenshot('02_strict_policy_unsupported_error.png', 320, 320);

    // Switch back to res-alpha-1; test CAS 409, idempotency replay, and Step-Up reuse 409
    await ownerPage.selectOptionWhenPresent('[data-testid="entry-resource-select"]', 'res-alpha-1');
    await ownerPage.waitEntrySettled('entry-panel-policy');

    const stalePol = await ownerPage.browserContractCall(
      'CR-01.resource.update.v1',
      {
        request_id: randId('req'),
        idempotency_key: randId('idem'),
        expected_version: 99,
        scope: alphaPrimaryScope,
        input: {
          intent: 'CONFIGURE',
          resource_id: 'res-alpha-1',
          name: 'Alpha Primary Group',
          entry_mode: 'FLEXIBLE',
          initial_space_ids: ['res-alpha-1'],
          expected_policy_revision: 1,
        },
      },
      { expectError: true },
    );
    assert(
      stalePol.status === 409 && stalePol.json?.code === 'VERSION_CONFLICT',
      `C01_CAS expected 409 VERSION_CONFLICT, got ${stalePol.status} ${stalePol.json?.code}`,
    );

    const polProof1 = await mintDirectStepUpProof(ownerPage, alphaScope, 'CR-01.resource.update.v1', 'res-alpha-1');
    const idemPol = randId('idem-pol');
    const swFlexBody = {
      request_id: randId('req'),
      idempotency_key: idemPol,
      expected_version: 1,
      scope: alphaPrimaryScope,
      input: {
        intent: 'CONFIGURE',
        resource_id: 'res-alpha-1',
        name: 'Alpha Primary Group',
        entry_mode: 'FLEXIBLE',
        initial_space_ids: ['res-alpha-1'],
        expected_policy_revision: 1,
      },
      security_references: { proof_id: polProof1 },
    };
    const swFlex = await ownerPage.browserContractCall('CR-01.resource.update.v1', swFlexBody);
    assert(
      swFlex.status === 200 && swFlex.json?.result?.entry_policy_revision === 2 && swFlex.json?.result?.version === 2,
      `C01_SW_FLEX failed: status=${swFlex.status} body=${JSON.stringify(swFlex.json)}`,
    );
    // Idempotent replay with same key & payload succeeds without consuming proof again
    const swFlexReplay = await ownerPage.browserContractCall('CR-01.resource.update.v1', {
      ...swFlexBody,
      request_id: randId('req'),
    });
    assert(
      swFlexReplay.status === 200 && swFlexReplay.json?.result?.entry_policy_revision === 2,
      `C01_IDEM_REPLAY failed: ${swFlexReplay.status}`,
    );
    // Reusing consumed Step-Up proof on a NEW revision fails 409 INVALID_STATE
    const reuseProof = await ownerPage.browserContractCall(
      'CR-01.resource.update.v1',
      {
        request_id: randId('req'),
        idempotency_key: randId('idem'),
        expected_version: 2,
        scope: alphaPrimaryScope,
        input: {
          intent: 'CONFIGURE',
          resource_id: 'res-alpha-1',
          name: 'Alpha Primary Group',
          entry_mode: 'STRICT',
          initial_space_ids: ['res-alpha-1'],
          expected_policy_revision: 2,
        },
        security_references: { proof_id: polProof1 },
      },
      { expectError: true },
    );
    assert(
      reuseProof.status === 409 && reuseProof.json?.code === 'INVALID_STATE',
      `C01_PROOF_REUSE expected 409 INVALID_STATE, got ${reuseProof.status} ${reuseProof.json?.code}`,
    );
    // Switch back to STRICT with fresh proof (v3 / r3)
    const polProof2 = await mintDirectStepUpProof(ownerPage, alphaScope, 'CR-01.resource.update.v1', 'res-alpha-1');
    const swStrict = await ownerPage.browserContractCall('CR-01.resource.update.v1', {
      request_id: randId('req'),
      idempotency_key: randId('idem'),
      expected_version: 2,
      scope: alphaPrimaryScope,
      input: {
        intent: 'CONFIGURE',
        resource_id: 'res-alpha-1',
        name: 'Alpha Primary Group',
        entry_mode: 'STRICT',
        initial_space_ids: ['res-alpha-1'],
        expected_policy_revision: 2,
      },
      security_references: { proof_id: polProof2 },
    });
    assert(
      swStrict.status === 200 && swStrict.json?.result?.entry_policy_revision === 3 && swStrict.json?.result?.version === 3,
      `C01_SW_STRICT failed: ${swStrict.status} ${JSON.stringify(swStrict.json)}`,
    );
    console.log('DEV29_CRITERION_01=PASS');

    // =========================================================================
    // CRITERION 02: STRICT Join Request, GuardQuery & Frozen Policy Snapshot
    // PNG: 03_strict_join_request_query.png
    // =========================================================================
    setStep('C02_STRICT_JOIN_QUERY');
    const appPage = await browser.newIsolatedPage(opts.baseUrl, opts.screenshotDir, { width: 390, height: 844 }, capturedHashes);
    try {
      await appPage.loginSyntheticApi('applicant');
      const st = await appPage.browserContractCall('CR-04.onboarding.start.v1', {
        request_id: randId('req'),
        idempotency_key: randId('idem'),
        expected_version: 1,
        scope: alphaScope,
        input: { community_id: 'comm-alpha' },
      });
      assert(st.status === 200 && st.json?.result?.submission_id, `C02_START failed: ${st.status}`);
      applicantSubId = st.json.result.submission_id;
      const sub = await appPage.browserContractCall('CR-05.source.submit.v1', {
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
      assert(sub.status === 200 && sub.json?.result?.state === 'SUBMITTED', `C02_SUBMIT failed: ${sub.status}`);
    } finally {
      await appPage.close();
    }

    const joinReq = await postEntryEvent(opts.baseUrl, adapterToken, {
      kind: 'CHAT_JOIN_REQUEST',
      resource_id: 'res-alpha-1',
      community_id: 'comm-alpha',
      subject_id: 'subj-dev25-applicant',
      via_managed_route: true,
      submission_id: applicantSubId,
    });
    assert(
      joinReq.status === 200
        && joinReq.json?.result?.frozen_entry_mode === 'STRICT'
        && joinReq.json?.result?.guard_query_state === 'ACTIVE'
        && typeof joinReq.json?.result?.guard_query_id === 'string',
      `C02_JOIN_REQ failed: status=${joinReq.status} body=${JSON.stringify(joinReq.json)}`,
    );
    strictGuardQueryId = joinReq.json.result.guard_query_id;

    // Also create a second managed STRICT GuardQuery for sub-applicant-2 while res-alpha-1 is STRICT
    // so C04 can verify live TG-M02 APPROVE after rights restoration.
    const joinReq2 = await postEntryEvent(opts.baseUrl, adapterToken, {
      kind: 'CHAT_JOIN_REQUEST',
      resource_id: 'res-alpha-1',
      community_id: 'comm-alpha',
      subject_id: 'sub-applicant-2',
      via_managed_route: true,
    });
    assert(
      joinReq2.status === 200
        && joinReq2.json?.result?.frozen_entry_mode === 'STRICT'
        && joinReq2.json?.result?.guard_query_state === 'ACTIVE'
        && typeof joinReq2.json?.result?.guard_query_id === 'string',
      `C02_JOIN_REQ2 failed: status=${joinReq2.status} body=${JSON.stringify(joinReq2.json)}`,
    );
    strictGuardQueryId2 = joinReq2.json.result.guard_query_id;

    await ownerPage.clickWhenEnabled('[data-testid="entry-refresh-btn"]');
    await ownerPage.waitEntrySettled('entry-panel-policy');
    await ownerPage.clickWhenEnabled('[data-testid="entry-tab-guard"]');
    await ownerPage.waitEntrySettled('entry-panel-guard');
    await ownerPage.waitForSelector('[data-testid="guard-query-state-badge"]');
    await ownerPage.scrollBelowHeader('[data-testid="guard-query-card"]', { extraGap: 12 });
    await ownerPage.captureScreenshot('03_strict_join_request_query.png', 320, 320);
    console.log('DEV29_CRITERION_02=PASS');

    // =========================================================================
    // CRITERION 03: FLEXIBLE Policy Switch, Restrictions, Independent MANUAL Sanction & BasicGroup Reject
    // PNGs: 04_flexible_policy_onboarding_restriction.png,
    //       05_flexible_complete_preserves_manual_sanction.png,
    //       06_basic_group_restriction_rejected.png
    // =========================================================================
    setStep('C03_FLEXIBLE_RESTRICTIONS');
    await ownerPage.clickWhenEnabled('[data-testid="entry-tab-policy"]');
    await ownerPage.waitEntrySettled('entry-panel-policy');
    await ownerPage.selectOptionWhenPresent('[data-testid="entry-mode-select"]', 'FLEXIBLE');
    await ownerPage.completeStepUp('entry-policy-stepup');
    await ownerPage.clickWhenEnabled('[data-testid="entry-policy-save-btn"]');
    await ownerPage.waitForSelector('[data-testid="entry-policy-saved-banner"]');
    await ownerPage.waitEntrySettled('entry-panel-policy');

    // Verify frozen episode policy stayed STRICT even after resource switched to FLEXIBLE
    const frozenModeText = await ownerPage.textOf('[data-testid="entry-frozen-mode-badge"]');
    assert(Boolean(frozenModeText && frozenModeText.includes('STRICT')), `C03 frozen mode drifted: ${frozenModeText}`);

    // Open Flexible tab: apply ONBOARDING restriction AND independent MANUAL sanction
    await ownerPage.clickWhenEnabled('[data-testid="entry-tab-flexible"]');
    await ownerPage.waitEntrySettled('entry-panel-flexible');

    await ownerPage.selectOptionWhenPresent('[data-testid="restriction-cause-select"]', 'ONBOARDING');
    await ownerPage.clickWhenEnabled('[data-testid="restriction-apply-btn"]');
    await ownerPage.waitForCondition(
      `Boolean(document.querySelector('[data-testid="restriction-item"][data-restriction-cause="ONBOARDING"][data-restriction-state="IN_FORCE"]'))`,
      'ONBOARDING restriction applied',
      15_000,
    );

    await ownerPage.selectOptionWhenPresent('[data-testid="restriction-cause-select"]', 'MANUAL');
    await ownerPage.clickWhenEnabled('[data-testid="restriction-apply-btn"]');
    await ownerPage.waitForCondition(
      `Boolean(document.querySelector('[data-testid="restriction-item"][data-restriction-cause="MANUAL"][data-restriction-state="IN_FORCE"]'))`,
      'MANUAL sanction applied',
      15_000,
    );
    await ownerPage.scrollBelowHeader('[data-testid="restrictions-list"]', { extraGap: 12 });
    await ownerPage.captureScreenshot('04_flexible_policy_onboarding_restriction.png', 320, 320);

    // Complete flexible onboarding -> lifts ONLY ONBOARDING, preserves MANUAL IN_FORCE!
    await ownerPage.clickWhenEnabled('[data-testid="flexible-complete-btn"]');
    await ownerPage.waitForSelector('[data-testid="flexible-complete-banner"]');
    await ownerPage.waitForCondition(
      `(() => {
        const onb = document.querySelector('[data-testid="restriction-item"][data-restriction-cause="ONBOARDING"][data-restriction-state="LIFTED"]');
        const man = document.querySelector('[data-testid="restriction-item"][data-restriction-cause="MANUAL"][data-restriction-state="IN_FORCE"]');
        return Boolean(onb && man);
      })()`,
      'ONBOARDING lifted and MANUAL preserved IN_FORCE',
      15_000,
    );
    await ownerPage.scrollBelowHeader('[data-testid="flexible-complete-banner"]', { extraGap: 12 });
    await ownerPage.captureScreenshot('05_flexible_complete_preserves_manual_sanction.png', 320, 320);

    // BasicGroup restriction apply MUST be rejected with 409 BASIC_GROUP_RESTRICTION_UNSUPPORTED
    await ownerPage.selectOptionWhenPresent('[data-testid="entry-resource-select"]', 'res-alpha-basic');
    await ownerPage.waitEntrySettled('entry-panel-flexible');
    ownerPage.allowExpectedNetworkErrors = true;
    try {
      await ownerPage.clickWhenEnabled('[data-testid="restriction-apply-btn"]');
      await ownerPage.waitForSelector('[data-testid="restriction-error-banner"]');
    } finally {
      ownerPage.allowExpectedNetworkErrors = false;
    }
    await ownerPage.scrollBelowHeader('[data-testid="restriction-error-banner"]', { extraGap: 12 });
    await ownerPage.captureScreenshot('06_basic_group_restriction_rejected.png', 320, 320);
    console.log('DEV29_CRITERION_03=PASS');

    // =========================================================================
    // CRITERION 04: Guard Capability vs Assignment, Query Expiry & Rights Lost Degraded
    // PNGs: 07_guard_capability_vs_assignment.png,
    //       08_guard_query_expired_form_preserved.png,
    //       09_guard_rights_lost_degraded.png
    // =========================================================================
    setStep('C04_GUARD_LIFECYCLE');
    await ownerPage.selectOptionWhenPresent('[data-testid="entry-resource-select"]', 'res-alpha-1');
    await ownerPage.waitEntrySettled('entry-panel-flexible');
    await ownerPage.clickWhenEnabled('[data-testid="entry-tab-guard"]');
    await ownerPage.waitEntrySettled('entry-panel-guard');

    // Unassign guard first, then send via_set_my_settings=true -> MUST NOT flip guard_assigned!
    const unassign = await postEntryEvent(opts.baseUrl, adapterToken, {
      kind: 'GUARD_ASSIGNMENT_UPDATE',
      resource_id: 'res-alpha-1',
      guard_assigned: 'FALSE',
    });
    assert(unassign.status === 200, `C04_UNASSIGN failed: ${unassign.status}`);
    const capOnly = await postEntryEvent(opts.baseUrl, adapterToken, {
      kind: 'GUARD_CAPABILITY_UPDATE',
      resource_id: 'res-alpha-1',
      guard_capable: 'TRUE',
      via_set_my_settings: true,
    });
    assert(capOnly.status === 200, `C04_CAP_UPDATE failed: ${capOnly.status}`);

    await ownerPage.clickWhenEnabled('[data-testid="guard-verify-btn"]');
    await ownerPage.waitForSelector('[data-testid="guard-notice-banner"]');
    await ownerPage.waitEntrySettled('entry-panel-guard');
    const capBadge = await ownerPage.textOf('[data-testid="guard-capable-badge"]');
    const assBadge = await ownerPage.textOf('[data-testid="guard-assigned-badge"]');
    assert(
      Boolean(capBadge && capBadge.includes('TRUE') && assBadge && assBadge.includes('FALSE')),
      `C04_CAP_VS_ASSIGN expected TRUE vs FALSE, got cap=${capBadge} ass=${assBadge}`,
    );
    await ownerPage.scrollBelowHeader('[data-testid="entry-panel-guard"]', { extraGap: 10 });
    await ownerPage.captureScreenshot('07_guard_capability_vs_assignment.png', 320, 320);

    // Re-assign guard bot, then expire strictGuardQueryId -> late answer rejected, form submission preserved!
    const reassign = await postEntryEvent(opts.baseUrl, adapterToken, {
      kind: 'GUARD_ASSIGNMENT_UPDATE',
      resource_id: 'res-alpha-1',
      guard_assigned: 'TRUE',
      guard_bot_id: 'bot-dev25-alpha',
    });
    assert(reassign.status === 200, `C04_REASSIGN failed: ${reassign.status}`);

    const expQ = await postEntryEvent(opts.baseUrl, adapterToken, {
      kind: 'GUARD_QUERY_EXPIRE',
      query_id: strictGuardQueryId,
    });
    assert(expQ.status === 200, `C04_EXPIRE_QUERY failed: ${expQ.status}`);

    const lateAns = await ownerPage.browserContractCall(
      'CR-04.entry.action.v1',
      {
        request_id: randId('req'),
        idempotency_key: randId('idem'),
        scope: alphaPrimaryScope,
        input: {
          intent: 'ANSWER_GUARD_QUERY',
          resource_id: 'res-alpha-1',
          query_id: strictGuardQueryId,
          action: 'APPROVE',
        },
      },
      { expectError: true },
    );
    assert(
      lateAns.status === 409,
      `C04_LATE_ANSWER expected 409 on expired query, got ${lateAns.status} ${lateAns.json?.code}`,
    );

    await ownerPage.clickWhenEnabled('[data-testid="entry-refresh-btn"]');
    await ownerPage.waitEntrySettled('entry-panel-guard');
    await ownerPage.waitForSelector('[data-testid="guard-query-expired-banner"]');
    const preservedSub = await ownerPage.textOf('[data-testid="guard-preserved-submission"]');
    assert(Boolean(preservedSub && preservedSub.includes('SUBMITTED')), `C04 form not preserved: ${preservedSub}`);
    await ownerPage.scrollBelowHeader('[data-testid="guard-query-expired-banner"]', { extraGap: 12 });
    await ownerPage.captureScreenshot('08_guard_query_expired_form_preserved.png', 320, 320);

    // Rights lost via my_chat_member -> degraded alert in UI
    const rightsLost = await postEntryEvent(opts.baseUrl, adapterToken, {
      kind: 'MY_CHAT_MEMBER_RIGHTS_CHANGE',
      resource_id: 'res-alpha-1',
      bot_is_admin: true,
      can_invite_users: false,
      can_restrict_members: false,
    });
    assert(rightsLost.status === 200, `C04_RIGHTS_LOST failed: ${rightsLost.status}`);

    await ownerPage.clickWhenEnabled('[data-testid="entry-refresh-btn"]');
    await ownerPage.waitEntrySettled('entry-panel-guard');
    await ownerPage.waitForSelector('[data-testid="guard-degraded-alert"]');
    await ownerPage.scrollBelowHeader('[data-testid="guard-degraded-alert"]', { extraGap: 12 });
    await ownerPage.captureScreenshot('09_guard_rights_lost_degraded.png', 320, 320);

    // Restore rights & verify live TG-M02 APPROVE on the active STRICT GuardQuery for sub-applicant-2
    const rightsRestored = await postEntryEvent(opts.baseUrl, adapterToken, {
      kind: 'MY_CHAT_MEMBER_RIGHTS_CHANGE',
      resource_id: 'res-alpha-1',
      bot_is_admin: true,
      can_invite_users: true,
      can_restrict_members: true,
    });
    assert(rightsRestored.status === 200, `C04_RIGHTS_RESTORE failed: ${rightsRestored.status}`);

    const ansOk = await ownerPage.browserContractCall('CR-04.entry.action.v1', {
      request_id: randId('req'),
      idempotency_key: randId('idem'),
      scope: alphaPrimaryScope,
      input: {
        intent: 'ANSWER_GUARD_QUERY',
        resource_id: 'res-alpha-1',
        query_id: strictGuardQueryId2,
        action: 'APPROVE',
      },
    });
    assert(
      ansOk.status === 200 && ansOk.json?.result?.query_state === 'APPROVED',
      `C04_TG_M02_APPROVE failed: ${ansOk.status} ${JSON.stringify(ansOk.json)}`,
    );
    console.log('DEV29_CRITERION_04=PASS');

    // =========================================================================
    // CRITERION 05: Fallback Bypass REENTER, ENTRY_UNAVAILABLE/SUPPORT & Channel vs Discussion
    // PNGs: 10_fallback_bypass_reenter_action.png,
    //       11_entry_unavailable_support_only.png,
    //       12_channel_vs_discussion_separated.png
    // =========================================================================
    setStep('C05_FALLBACK_CHANNEL');
    const bypass = await postEntryEvent(opts.baseUrl, adapterToken, {
      kind: 'CHAT_MEMBER_JOIN_DIRECT',
      resource_id: 'res-alpha-1',
      community_id: 'comm-alpha',
      subject_id: 'subj-dev25-applicant',
      route_source: 'OLD_INVITE_LINK',
      dm_available: true,
    });
    assert(
      bypass.status === 200
        && bypass.json?.result?.silent_access_granted === false
        && Boolean(bypass.json?.result?.recovery_action),
      `C05_BYPASS failed: ${bypass.status} ${JSON.stringify(bypass.json)}`,
    );

    await ownerPage.clickWhenEnabled('[data-testid="entry-tab-fallback"]');
    await ownerPage.waitEntrySettled('entry-panel-fallback');
    await ownerPage.clickWhenEnabled('[data-testid="entry-refresh-btn"]');
    await ownerPage.waitEntrySettled('entry-panel-fallback');
    await ownerPage.clickWhenEnabled('[data-testid="entry-request-recovery-btn"]');
    await ownerPage.waitForSelector('[data-testid="entry-fallback-notice"]');
    await ownerPage.scrollBelowHeader('[data-testid="entry-fallback-banner"]', { extraGap: 10 });
    await ownerPage.captureScreenshot('10_fallback_bypass_reenter_action.png', 320, 320);

    // Lose bot admin rights -> ENTRY_UNAVAILABLE / SUPPORT without silent access
    await postEntryEvent(opts.baseUrl, adapterToken, {
      kind: 'MY_CHAT_MEMBER_RIGHTS_CHANGE',
      resource_id: 'res-alpha-1',
      bot_is_admin: false,
      can_invite_users: false,
      can_restrict_members: false,
    });
    await ownerPage.clickWhenEnabled('[data-testid="entry-refresh-btn"]');
    await ownerPage.waitEntrySettled('entry-panel-fallback');
    await ownerPage.waitForSelector('[data-testid="entry-unavailable-warning"]');
    await ownerPage.scrollBelowHeader('[data-testid="entry-unavailable-warning"]', { extraGap: 12 });
    await ownerPage.captureScreenshot('11_entry_unavailable_support_only.png', 320, 320);

    // Restore res-alpha-1 rights cleanly
    await postEntryEvent(opts.baseUrl, adapterToken, {
      kind: 'MY_CHAT_MEMBER_RIGHTS_CHANGE',
      resource_id: 'res-alpha-1',
      bot_is_admin: true,
      can_invite_users: true,
      can_restrict_members: true,
    });

    // Separate broadcast channel read (true) vs linked discussion membership (ABSENT)
    const chDisc = await postEntryEvent(opts.baseUrl, adapterToken, {
      kind: 'CHANNEL_DISCUSSION_EVENT',
      channel_resource_id: 'res-alpha-channel',
      discussion_resource_id: 'res-alpha-discussion',
      subject_id: 'subj-dev25-applicant',
      channel_read_observed: true,
      discussion_presence: 'ABSENT',
    });
    assert(
      chDisc.status === 200
        && chDisc.json?.result?.channel_read_observed === true
        && chDisc.json?.result?.discussion_member_observed === 'ABSENT'
        && chDisc.json?.result?.discussion_auto_admitted === false,
      `C05_CHANNEL_DISC failed: ${chDisc.status} ${JSON.stringify(chDisc.json)}`,
    );

    await ownerPage.selectOptionWhenPresent('[data-testid="entry-resource-select"]', 'res-alpha-channel');
    await ownerPage.waitEntrySettled('entry-panel-fallback');
    await ownerPage.waitForSelector('[data-testid="entry-channel-read-card"]');
    await ownerPage.waitForSelector('[data-testid="entry-discussion-member-card"]');
    await ownerPage.scrollBelowHeader('[data-testid="entry-channel-read-card"]', { extraGap: 12 });
    await ownerPage.captureScreenshot('12_channel_vs_discussion_separated.png', 320, 320);
    console.log('DEV29_CRITERION_05=PASS');

    // =========================================================================
    // CRITERION 06: Reminders, Rolling 24h UTC Gate (23:59 -> 00:01), UNKNOWN Gate & DM Fallback
    // PNGs: 13_reminder_scheduled_and_suppressed_24h.png,
    //       14_reminder_unknown_gate_and_dm_fallback.png
    // =========================================================================
    setStep('C06_REMINDERS_24H');
    await ownerPage.selectOptionWhenPresent('[data-testid="entry-resource-select"]', 'res-alpha-1');
    await ownerPage.waitEntrySettled('entry-panel-fallback');
    await ownerPage.clickWhenEnabled('[data-testid="entry-tab-reminders"]');
    await ownerPage.waitEntrySettled('entry-panel-reminders');

    // Read exact policy.version for CAS on SCHEDULE_REMINDER and compute a UTC 23:59 -> 00:01 pair
    // relative to real wall-clock UTC so `suppressed_now` in UI projection is guaranteed true.
    const remProj = await ownerPage.browserContractCall(
      'CR-04.entry.projection.v1',
      { request_id: randId('req'), scope: alphaPrimaryScope, input: { resource_id: 'res-alpha-1', view: 'ADMIN' } },
      { includeCsrf: false },
    );
    const remPolicyVer = Number(remProj.json?.result?.policy?.version || 1);
    const nowSec = Math.floor(Date.now() / 1000);
    const nowUtc = new Date(nowSec * 1000);
    let t2359 = Math.floor(Date.UTC(nowUtc.getUTCFullYear(), nowUtc.getUTCMonth(), nowUtc.getUTCDate(), 23, 59, 0) / 1000);
    if (t2359 > nowSec) {
      t2359 -= 86400;
    }
    if (t2359 + 86400 - nowSec < 120) {
      t2359 += 86400;
    }
    const t2259 = t2359 - 3600;
    const t0001 = t2359 + 120;

    const sch1 = await ownerPage.browserContractCall('CR-04.entry.action.v1', {
      request_id: randId('req'),
      idempotency_key: randId('idem'),
      expected_version: remPolicyVer,
      scope: alphaPrimaryScope,
      input: {
        intent: 'SCHEDULE_REMINDER',
        resource_id: 'res-alpha-1',
        community_id: 'comm-alpha',
        subject_id: 'subj-dev25-applicant',
        notice_kind: 'ONB_REM',
        first_received_at_secs: t2259,
        episode_expiry_secs: t2359 + 604800,
        dm_available: true,
      },
    });
    assert(sch1.status === 200 && sch1.json?.result?.reminder_id, `C06_SCHED1 failed: ${sch1.status} ${JSON.stringify(sch1.json)}`);

    const tick1 = await postEntryEvent(opts.baseUrl, adapterToken, {
      kind: 'REMINDER_TICK',
      resource_id: 'res-alpha-1',
      subject_id: 'subj-dev25-applicant',
      now_secs: t2359,
      simulate_unknown_delivery: false,
      dm_available: true,
    });
    assert(
      tick1.status === 200 && tick1.json?.result?.admitted_count === 1 && Array.isArray(tick1.json?.result?.operation_ids) && tick1.json.result.operation_ids.length === 1,
      `C06_TICK1 failed: ${tick1.status} ${JSON.stringify(tick1.json)}`,
    );
    queuedOpId = tick1.json.result.operation_ids[0];

    // Schedule reminder #2 due at 00:01 UTC next calendar day -> MUST be SUPPRESSED by rolling 24h gate!
    const sch2 = await ownerPage.browserContractCall('CR-04.entry.action.v1', {
      request_id: randId('req'),
      idempotency_key: randId('idem'),
      expected_version: remPolicyVer,
      scope: alphaPrimaryScope,
      input: {
        intent: 'SCHEDULE_REMINDER',
        resource_id: 'res-alpha-1',
        community_id: 'comm-alpha',
        subject_id: 'subj-dev25-applicant',
        notice_kind: 'ONB_REM',
        first_received_at_secs: t0001 - 3600,
        episode_expiry_secs: t2359 + 604800,
        dm_available: true,
      },
    });
    assert(sch2.status === 200 && sch2.json?.result?.reminder_id, `C06_SCHED2 failed: ${sch2.status} ${JSON.stringify(sch2.json)}`);
    cancelledRemId = sch2.json.result.reminder_id;

    const tick2 = await postEntryEvent(opts.baseUrl, adapterToken, {
      kind: 'REMINDER_TICK',
      resource_id: 'res-alpha-1',
      subject_id: 'subj-dev25-applicant',
      now_secs: t0001,
      simulate_unknown_delivery: false,
      dm_available: true,
    });
    assert(
      tick2.status === 200 && tick2.json?.result?.admitted_count === 0 && tick2.json?.result?.suppressed_count >= 1,
      `C06_ROLLING_24H expected 0 admitted & >=1 suppressed across 23:59->00:01 UTC, got ${JSON.stringify(tick2.json)}`,
    );

    await ownerPage.clickWhenEnabled('[data-testid="entry-refresh-btn"]');
    await ownerPage.waitEntrySettled('entry-panel-reminders');
    await ownerPage.waitForSelector('[data-testid="reminder-suppression-card"]');
    await ownerPage.scrollBelowHeader('[data-testid="reminder-suppression-card"]', { extraGap: 10 });
    await ownerPage.captureScreenshot('13_reminder_scheduled_and_suppressed_24h.png', 320, 320);

    // Cancel unsent scheduled reminder #2 cleanly -> CANCELLED (never alters admitted reminder or gate)
    const cancRem = await ownerPage.browserContractCall('CR-04.entry.action.v1', {
      request_id: randId('req'),
      idempotency_key: randId('idem'),
      scope: alphaPrimaryScope,
      input: {
        intent: 'CANCEL_REMINDER',
        reminder_id: cancelledRemId,
        reason: 'TEST_CANCEL_UNSENT',
      },
    });
    assert(cancRem.status === 200 && cancRem.json?.result?.state === 'CANCELLED', `C06_CANCEL_REM failed: ${cancRem.status} ${JSON.stringify(cancRem.json)}`);

    // UNKNOWN delivery outcome preserves suppression gate + DM unavailable -> FALLBACK_INSTRUCTION on sub-applicant-2
    const tUnkEval = nowSec - 30;
    const tBase2 = tUnkEval - 3700;
    const schUnk = await ownerPage.browserContractCall('CR-04.entry.action.v1', {
      request_id: randId('req'),
      idempotency_key: randId('idem'),
      expected_version: remPolicyVer,
      scope: alphaPrimaryScope,
      input: {
        intent: 'SCHEDULE_REMINDER',
        resource_id: 'res-alpha-1',
        community_id: 'comm-alpha',
        subject_id: 'sub-applicant-2',
        notice_kind: 'ONB_REM',
        first_received_at_secs: tBase2,
        episode_expiry_secs: tUnkEval + 604800,
        dm_available: false,
      },
    });
    assert(schUnk.status === 200 && schUnk.json?.result?.reminder_id, `C06_SCHED_UNK failed: ${schUnk.status} ${JSON.stringify(schUnk.json)}`);

    const tickUnk = await postEntryEvent(opts.baseUrl, adapterToken, {
      kind: 'REMINDER_TICK',
      resource_id: 'res-alpha-1',
      subject_id: 'sub-applicant-2',
      now_secs: tUnkEval,
      simulate_unknown_delivery: true,
      dm_available: false,
    });
    assert(
      tickUnk.status === 200 && tickUnk.json?.result?.admitted_count === 1 && tickUnk.json?.result?.operation_ids?.length === 1,
      `C06_TICK_UNK failed: ${tickUnk.status} ${JSON.stringify(tickUnk.json)}`,
    );
    unknownOpId = tickUnk.json.result.operation_ids[0];

    await ownerPage.selectOptionWhenPresent('[data-testid="entry-subject-select"]', 'sub-applicant-2');
    await ownerPage.waitEntrySettled('entry-panel-reminders');
    await ownerPage.waitForSelector('[data-testid="reminder-unknown-gate-badge"]');
    await ownerPage.scrollBelowHeader('[data-testid="reminders-list"]', { extraGap: 12 });
    await ownerPage.captureScreenshot('14_reminder_unknown_gate_and_dm_fallback.png', 320, 320);
    console.log('DEV29_CRITERION_06=PASS');

    // =========================================================================
    // CRITERION 07: Operations Lifecycle, Dispatched Honest UNKNOWN (No Fake Cancel) & Reconcile
    // PNG: 15_operation_unknown_and_reconcile.png
    // =========================================================================
    setStep('C07_OPERATIONS_RECONCILE');
    // 1. Cancel attempt on dispatched QUEUED reminder op -> honest UNKNOWN + DISPATCHED_CANNOT_PROVE_UNSENT (never fakes CANCELLED)
    const cancQueued = await ownerPage.browserContractCall('CR-10.operation.cancel.v1', {
      request_id: randId('req'),
      idempotency_key: randId('idem'),
      expected_version: 1,
      scope: alphaPrimaryScope,
      input: { operation_id: queuedOpId },
    });
    assert(
      cancQueued.status === 200
        && cancQueued.json?.result?.state === 'UNKNOWN'
        && cancQueued.json?.result?.reason_code === 'DISPATCHED_CANNOT_PROVE_UNSENT'
        && Number(cancQueued.json?.result?.version) >= 2,
      `C07_CANCEL_QUEUED expected honest UNKNOWN/DISPATCHED_CANNOT_PROVE_UNSENT, got ${cancQueued.status} ${JSON.stringify(cancQueued.json)}`,
    );

    // 2. Attempt cancel on already-dispatched UNKNOWN op -> honest UNKNOWN + DISPATCHED_CANNOT_PROVE_UNSENT!
    const cancDispatched = await ownerPage.browserContractCall('CR-10.operation.cancel.v1', {
      request_id: randId('req'),
      idempotency_key: randId('idem'),
      expected_version: 1,
      scope: alphaPrimaryScope,
      input: { operation_id: unknownOpId },
    });
    assert(
      cancDispatched.status === 200
        && cancDispatched.json?.result?.state === 'UNKNOWN'
        && cancDispatched.json?.result?.reason_code === 'DISPATCHED_CANNOT_PROVE_UNSENT',
      `C07_CANCEL_DISPATCHED expected honest UNKNOWN/DISPATCHED_CANNOT_PROVE_UNSENT, got ${cancDispatched.status} ${JSON.stringify(cancDispatched.json)}`,
    );
    const unknownOpVerAfterCancel = Number(cancDispatched.json.result.version || 2);

    // 3. View Operations tab showing 3-axis separation & UNKNOWN operation before reconciling
    await ownerPage.selectOptionWhenPresent('[data-testid="entry-subject-select"]', '');
    await ownerPage.waitEntrySettled('entry-panel-reminders');
    await ownerPage.clickWhenEnabled('[data-testid="entry-tab-operations"]');
    await ownerPage.waitEntrySettled('entry-panel-operations');
    await ownerPage.waitForSelector('[data-testid="ops-three-axis-grid"]');
    await ownerPage.waitForSelector('[data-testid="operations-list"]');
    await ownerPage.scrollBelowHeader('[data-testid="ops-three-axis-grid"]', { extraGap: 10 });
    await ownerPage.captureScreenshot('15_operation_unknown_and_reconcile.png', 320, 320);

    // 4. Reconcile UNKNOWN op with verified PRESENT observation -> CONFIRMED!
    const recOk = await ownerPage.browserContractCall('CR-10.operation.reconcile.v1', {
      request_id: randId('req'),
      idempotency_key: randId('idem'),
      expected_version: unknownOpVerAfterCancel,
      scope: alphaPrimaryScope,
      input: {
        operation_id: unknownOpId,
        telegram_observation: 'PRESENT',
      },
    });
    assert(
      recOk.status === 200 && recOk.json?.result?.state === 'CONFIRMED',
      `C07_RECONCILE failed: ${recOk.status} ${JSON.stringify(recOk.json)}`,
    );

    // 5. Verify CR-10.operation.list.v1 & CR-10.operation.read.v1
    const opList = await ownerPage.browserContractCall(
      'CR-10.operation.list.v1',
      { request_id: randId('req'), scope: alphaPrimaryScope, input: { resource_id: 'res-alpha-1' } },
      { includeCsrf: false },
    );
    assert(
      opList.status === 200
        && Array.isArray(opList.json?.result?.operation_ids)
        && opList.json.result.operation_ids.includes(unknownOpId),
      `C07_OP_LIST missing unknownOpId: ${opList.status}`,
    );
    const opRead = await ownerPage.browserContractCall(
      'CR-10.operation.read.v1',
      { request_id: randId('req'), scope: alphaPrimaryScope, input: { operation_id: unknownOpId } },
      { includeCsrf: false },
    );
    assert(
      opRead.status === 200 && opRead.json?.result?.state === 'CONFIRMED',
      `C07_OP_READ expected CONFIRMED: ${opRead.status} ${JSON.stringify(opRead.json)}`,
    );

    await ownerPage.assertCleanRuntime('C01_07_OWNER');
    await ownerPage.assertNoSecretLeaks('C01_07_OWNER');
    console.log('DEV29_CRITERION_07=PASS');
  } finally {
    await ownerPage.close();
  }

  fs.mkdirSync(path.dirname(opts.stateFile), { recursive: true });
  fs.writeFileSync(
    opts.stateFile,
    JSON.stringify({
      applicantSubId,
      strictGuardQueryId,
      strictGuardQueryId2,
      cancelledRemId,
      queuedOpId,
      unknownOpId,
      capturedHashes,
    }),
    { mode: 0o600 },
  );
}

async function runPhase2(browser, opts) {
  setStep('C08_RESTART_DURABILITY');
  assert(fs.existsSync(opts.stateFile), 'Phase 2 requires state file from Phase 1');
  const persisted = JSON.parse(fs.readFileSync(opts.stateFile, 'utf8'));
  const alphaPrimaryScope = { kind: 'TENANT', tenant_id: 'proj-alpha', resource_id: 'res-alpha-1' };
  const capturedHashes = { ...(persisted.capturedHashes || {}) };

  // =========================================================================
  // CRITERION 08: PostgreSQL Durability Across SIGTERM Restart & Authority Isolation
  // =========================================================================
  const ownerPage = await browser.newIsolatedPage(opts.baseUrl, opts.screenshotDir, { width: 390, height: 844 }, capturedHashes);
  try {
    await ownerPage.loginPersona('owner', 'home-owner');
    const projPost = await ownerPage.browserContractCall(
      'CR-04.entry.projection.v1',
      {
        request_id: randId('req'),
        scope: alphaPrimaryScope,
        input: { resource_id: 'res-alpha-1', view: 'ADMIN', subject_id: 'subj-dev25-applicant' },
      },
      { includeCsrf: false },
    );
    assert(projPost.status === 200 && projPost.json?.result, `C08_PROJ failed: ${projPost.status}`);
    const p = projPost.json.result;
    assert(
      Number(p.policy?.policy_revision) >= 3 && p.policy?.mode === 'FLEXIBLE',
      `C08_POLICY_DURABILITY mismatch: ${JSON.stringify(p.policy)}`,
    );
    const hasManualInForce = (p.restrictions || []).some((r) => r.cause === 'MANUAL' && r.state === 'IN_FORCE');
    const hasOnbLifted = (p.restrictions || []).some((r) => r.cause === 'ONBOARDING' && r.state === 'LIFTED');
    assert(hasManualInForce && hasOnbLifted, 'C08_RESTRICTIONS_DURABILITY lost after restart');

    const opReadPost = await ownerPage.browserContractCall(
      'CR-10.operation.read.v1',
      { request_id: randId('req'), scope: alphaPrimaryScope, input: { operation_id: persisted.unknownOpId } },
      { includeCsrf: false },
    );
    assert(opReadPost.status === 200 && opReadPost.json?.result?.state === 'CONFIRMED', 'C08_OP_RECONCILE lost after restart');

    const opCancPost = await ownerPage.browserContractCall(
      'CR-10.operation.read.v1',
      { request_id: randId('req'), scope: alphaPrimaryScope, input: { operation_id: persisted.queuedOpId } },
      { includeCsrf: false },
    );
    assert(
      opCancPost.status === 200 && opCancPost.json?.result?.state === 'UNKNOWN',
      `C08_OP_DISPATCHED_UNKNOWN lost after restart: ${opCancPost.status} ${JSON.stringify(opCancPost.json)}`,
    );
    const hasCancelledRem = (p.reminders?.items || []).some(
      (r) => r.id === persisted.cancelledRemId && r.state === 'CANCELLED',
    );
    assert(hasCancelledRem, 'C08_CANCELLED_REMINDER lost after restart');

    // Verify applicant denied ADMIN entry projection (403) and sees entry-forbidden-state on /app/entry-control
    const appDenyPage = await browser.newIsolatedPage(opts.baseUrl, opts.screenshotDir, { width: 390, height: 844 }, capturedHashes);
    try {
      await appDenyPage.loginPersona('applicant', 'home-applicant');
      const appAdminDeny = await appDenyPage.browserContractCall(
        'CR-04.entry.projection.v1',
        { request_id: randId('req'), scope: alphaPrimaryScope, input: { resource_id: 'res-alpha-1', view: 'ADMIN' } },
        { includeCsrf: false, expectError: true },
      );
      assert(appAdminDeny.status === 403, `C08_APP_ADMIN_DENY expected 403, got ${appAdminDeny.status}`);
      appDenyPage.allowExpectedNetworkErrors = true;
      try {
        await appDenyPage.navigate('/app/entry-control');
        await appDenyPage.waitForSelector('[data-testid="entry-forbidden-state"]');
      } finally {
        appDenyPage.allowExpectedNetworkErrors = false;
      }
      await appDenyPage.assertCleanRuntime('C08_APPLICANT');
    } finally {
      await appDenyPage.close();
    }

    // Verify foreign_owner isolated from proj-alpha res-alpha-1
    const foreignPage = await browser.newIsolatedPage(opts.baseUrl, opts.screenshotDir, { width: 390, height: 844 }, capturedHashes);
    try {
      await foreignPage.loginPersona('foreign_owner', 'home-owner');
      const fProj = await foreignPage.browserContractCall(
        'CR-04.entry.projection.v1',
        { request_id: randId('req'), scope: alphaPrimaryScope, input: { resource_id: 'res-alpha-1', view: 'ADMIN' } },
        { includeCsrf: false, expectError: true },
      );
      assert(fProj.status === 403 || fProj.status === 404, `C08_FOREIGN expected 403/404, got ${fProj.status}`);
    } finally {
      await foreignPage.close();
    }
    console.log('DEV29_CRITERION_08=PASS');

    // =========================================================================
    // CRITERION 09: Responsive (320px, 1280px), EN Locale, A11y & Offline
    // PNGs: 16_entry_control_mobile_320px.png,
    //       17_entry_control_desktop_1280px.png,
    //       18_entry_control_english.png
    // =========================================================================
    setStep('C09_RESPONSIVE_EN_A11Y');
    await ownerPage.clickWhenEnabled('[data-testid="nav-entry-control"]');
    await ownerPage.waitForSelector('[data-testid="entry-control-view"]');
    await ownerPage.waitEntrySettled('entry-panel-policy');

    // 16_entry_control_mobile_320px.png at 320x640
    await ownerPage.setViewport(320, 640);
    await sleep(120);
    await ownerPage.assertNoHorizontalOverflow('C09_320PX');
    await ownerPage.assertTouchTargets('C09_320PX');
    await ownerPage.scrollBelowHeader('[data-testid="entry-panel-policy"]', { extraGap: 10 });
    await ownerPage.captureScreenshot('16_entry_control_mobile_320px.png', 320, 320);

    // 17_entry_control_desktop_1280px.png at 1280x800 + prefers-reduced-motion + Tab traversal
    await ownerPage.setViewport(1280, 800);
    await sleep(140);
    await ownerPage.clickWhenEnabled('[data-testid="entry-tab-operations"]');
    await ownerPage.waitEntrySettled('entry-panel-operations');
    await ownerPage.assertNoHorizontalOverflow('C09_DESKTOP');
    await ownerPage.send('Emulation.setEmulatedMedia', {
      features: [{ name: 'prefers-reduced-motion', value: 'reduce' }],
    });
    const reducedOk = await ownerPage.evalJs(`window.matchMedia('(prefers-reduced-motion: reduce)').matches`);
    assert(reducedOk, 'C09_REDUCED_MOTION failed');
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
    await ownerPage.captureScreenshot('17_entry_control_desktop_1280px.png', 1200, 600);
    await ownerPage.send('Emulation.setEmulatedMedia', { features: [] });

    // 18_entry_control_english.png at 390x844 in EN locale
    await ownerPage.setViewport(390, 844);
    await sleep(120);
    await ownerPage.clickWhenEnabled('[data-testid="entry-tab-policy"]');
    await ownerPage.waitEntrySettled('entry-panel-policy');
    await ownerPage.clickWhenEnabled('[data-testid="lang-quick-toggle"]');
    await ownerPage.waitForCondition(
      `(() => { const t = document.querySelector('[data-testid="entry-control-view"]')?.textContent || ''; return /Entry Control/i.test(t); })()`,
      'EN locale entry control heading',
      10_000,
    );
    await ownerPage.waitForCondition(
      `(() => { const b = document.querySelector('[data-testid="lang-quick-toggle"]'); return Boolean(b && !b.disabled); })()`,
      'lang-quick-toggle settled',
      10_000,
    );
    await ownerPage.clickWhenEnabled('[data-testid="entry-refresh-btn"]');
    await ownerPage.waitEntrySettled('entry-panel-policy');
    await ownerPage.assertNoRawI18nKeys('C09_EN');
    const enBody = await ownerPage.textOf('[data-testid="entry-panel-policy"]');
    assert(Boolean(enBody && !/[А-Яа-яЁё]/.test(enBody)), `C09_EN Cyrillic leakage: ${String(enBody).slice(0, 200)}`);
    await ownerPage.scrollBelowHeader('[data-testid="entry-panel-policy"]', { extraGap: 10 });
    await ownerPage.captureScreenshot('18_entry_control_english.png', 320, 320);

    // CDP offline banner check
    ownerPage.allowExpectedNetworkErrors = true;
    try {
      await ownerPage.send('Network.emulateNetworkConditions', {
        offline: true,
        latency: 0,
        downloadThroughput: 0,
        uploadThroughput: 0,
      });
      await ownerPage.clickWhenEnabled('[data-testid="entry-refresh-btn"]');
      await ownerPage.waitForSelector('[data-testid="entry-offline-banner"]', 12_000);
    } finally {
      await ownerPage.send('Network.emulateNetworkConditions', {
        offline: false,
        latency: 0,
        downloadThroughput: -1,
        uploadThroughput: -1,
      });
      ownerPage.allowExpectedNetworkErrors = false;
    }

    await ownerPage.assertCleanRuntime('C08_09_OWNER');
    await ownerPage.assertNoSecretLeaks('C08_09_OWNER');
    console.log('DEV29_CRITERION_09=PASS');
  } finally {
    await ownerPage.close();
  }

  // =========================================================================
  // CRITERION 10: 18 Distinct PNGs & DEV29_ENTRY_MATRIX_JSON
  // =========================================================================
  setStep('C10_MATRIX_AND_PNGS');
  for (const name of REQUIRED_SCREENSHOTS) {
    assert(Boolean(capturedHashes[name]), `C10_PNG_MISSING hash for ${name}`);
    assert(fs.existsSync(path.join(opts.screenshotDir, name)), `C10_PNG_DISK missing ${name}`);
  }
  const uniqueCount = new Set(Object.values(capturedHashes)).size;
  assert(uniqueCount === 18, `C10_PNG_DISTINCT expected 18 distinct SHA-256 hashes, got ${uniqueCount}`);

  const entryMatrix = {
    features: {
      'FC-ENTRY-STRICT': 'PASS',
      'FC-ENTRY-FLEXIBLE': 'PASS',
      'FC-ENTRY-GUARD': 'PASS',
      'FC-ENTRY-FALLBACK': 'PASS',
      'FC-ENTRY-REMINDER': 'PASS',
    },
    restart_persisted: true,
    steps_count: 10,
    matrix: {
      c01_policy_stepup_cas_basic_reject: true,
      c02_strict_join_request_frozen_snapshot: true,
      c03_flexible_restriction_manual_sanction_preserved: true,
      c04_guard_capable_vs_assigned_expiry_rights_lost: true,
      c05_fallback_recovery_channel_discussion_separated: true,
      c06_reminder_rolling_24h_unknown_gate_dm_fallback: true,
      c07_operations_cancel_reconcile_three_axis: true,
      c08_pg_restart_durability_authority_isolation: true,
      c09_responsive_320_1280_en_a11y_offline: true,
      c10_all_18_distinct_clean_pngs: true,
    },
  };
  console.log(`DEV29_ENTRY_MATRIX_JSON=${JSON.stringify(entryMatrix)}`);
  console.log('DEV29_CRITERION_10=PASS');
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
  console.error(`DEV29_BROWSER_FAIL: ${currentStepTag}: ${msg}`);
  process.exit(1);
});
