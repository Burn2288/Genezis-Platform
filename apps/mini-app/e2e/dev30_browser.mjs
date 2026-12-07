#!/usr/bin/env node
/**
 * DEV-30 Stream 9 Real Headless Chromium CDP E2E Verification (`dev30_browser.mjs`).
 *
 * Pure Node 22.14.0 ESM (zero npm dependencies).
 * Exercises the live compiled Mini App served by real `--release genezis-core`
 * over isolated TLS PostgreSQL across a real `SIGTERM` Core restart onto a fresh port:
 *   - C01–C02: Product build/serve, Applicant onboarding submit -> live PENDING enqueue (`01_decision_queue.png`)
 *   - C03: Queue filtering (`PENDING`/`PROCESSED`/`ALL`) & Request Detail Card (`02_request_details.png`)
 *   - C04: Approve confirmation dialog -> `CR-07.request.decide.v1` + `CR-10.operation.read.v1` without faking Telegram presence (`03_approve_confirmation.png`, `04_approved_request.png`)
 *   - C05: Stale CAS `409 VERSION_CONFLICT` + Decline confirmation with reason (`05_decline_confirmation.png`, `06_declined_request.png`)
 *   - C08: Role/capability isolation (Moderator override 403 + hidden panel, Member/Applicant queue 403 + `queue-forbidden-state`, Foreign owner isolated) + `CR-06.access.{request,cancel}.v1`
 *   - C06: Owner Override (`CR-07.request.override.v1`) + immutable prior decision history (`07_owner_override.png`, `08_decision_history.png`)
 *   - C07: Applicant real decision status on `CommunityHomeView` & `OnboardingStatusView` keeping Telegram observation independent (`09_applicant_status.png`)
 *   - C09 (Phase 2 after SIGTERM restart onto fresh port): Full PG durability of approved/overridden decisions, linked operations & immutable history
 *   - C10 (Phase 2): Empty queue (`10_empty_queue.png`), `320px` mobile bounds (`11_mobile_320px.png`), `1280px` desktop + a11y (`12_desktop_queue.png`), EN locale (`13_english_queue.png`), offline banner, `DEV30_QUEUE_MATRIX_JSON`, and 13/13 distinct validated PNGs.
 */

import crypto from 'node:crypto';
import fs from 'node:fs';
import net from 'node:net';
import path from 'node:path';
import process from 'node:process';
import { spawn } from 'node:child_process';

const PNG_MAGIC = Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]);
const REQUIRED_SCREENSHOTS = [
  '01_decision_queue.png',
  '02_request_details.png',
  '03_approve_confirmation.png',
  '04_approved_request.png',
  '05_decline_confirmation.png',
  '06_declined_request.png',
  '07_owner_override.png',
  '08_decision_history.png',
  '09_applicant_status.png',
  '10_empty_queue.png',
  '11_mobile_320px.png',
  '12_desktop_queue.png',
  '13_english_queue.png',
];

const SEEDED_ALPHA_REQ_ID = 'areq-dev30-alpha-1';
const APPROVE_REASON = 'Verified applicant onboarding profile for Alpha Supergroup';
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
  assert(out.screenshotDir.length > 0, 'missing --screenshot-dir');
  assert(out.stateFile.length > 0, 'missing --state-file');
  return out;
}

function findChromeBinary(explicit) {
  if (explicit && fs.existsSync(explicit)) {
    return explicit;
  }
  const candidates = [
    process.env.DEV30_CHROME_BIN,
    process.env.DEV29_CHROME_BIN,
    process.env.DEV28_CHROME_BIN,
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
  const width = buf.readUInt32BE(16);
  const height = buf.readUInt32BE(20);
  return { width, height };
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
        const key = `${msg.sessionId || ''}:${msg.method}`;
        const set = this.listeners.get(key);
        if (set) {
          for (const fn of set) {
            try {
              fn(msg.params || {});
            } catch {
              // listener error ignored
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
    if (sessionId) {
      payload.sessionId = sessionId;
    }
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
      if (this.proc.exitCode === null) {
        this.proc.kill('SIGKILL');
      }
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

  async waitQueueSettled(timeoutMs = 15_000) {
    await this.waitForCondition(
      `(() => !document.querySelector('[data-testid="queue-loading-state"]') && Boolean(document.querySelector('[data-testid="decision-queue-view"]')) && Boolean(document.querySelector('[data-testid="queue-items-list"], [data-testid="queue-empty-state"]')))()`,
      'queue settled',
      timeoutMs,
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
      const boxViolations = [];
      for (const el of document.querySelectorAll('main select, main .select, main .card')) {
        const style = window.getComputedStyle(el);
        if (style.display === 'none' || style.visibility === 'hidden') continue;
        const rect = el.getBoundingClientRect();
        if (rect.width === 0 || rect.height === 0) continue;
        const id = el.getAttribute('data-testid') || el.id || el.className || el.tagName;
        if (rect.right > innerW + 1) {
          boxViolations.push(id + ':right=' + Math.round(rect.right) + '>innerW=' + innerW);
        }
        if (el.tagName === 'SELECT') {
          const card = el.closest('.card');
          if (card) {
            const cardRect = card.getBoundingClientRect();
            if (rect.right > cardRect.right + 1) {
              boxViolations.push(id + ':right=' + Math.round(rect.right) + '>cardRight=' + Math.round(cardRect.right));
            }
          }
        }
      }
      return { scrollW, innerW, boxViolations };
    })()`);
    assert(
      metrics.scrollW <= metrics.innerW + 1,
      `${label}: horizontal overflow scrollW=${metrics.scrollW} > innerW=${metrics.innerW}`,
    );
    assert(
      Array.isArray(metrics.boxViolations) && metrics.boxViolations.length === 0,
      `${label}: visible select/card overflowed bounds: ${metrics.boxViolations.join(', ')}`,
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
        if (rect.width < 43.5 || rect.height < 43.5) {
          bad.push((el.getAttribute('data-testid') || el.tagName) + ':' + Math.round(rect.width) + 'x' + Math.round(rect.height));
        }
      }
      return bad;
    })()`);
    assert(Array.isArray(violations) && violations.length === 0, `${label}: touch target <44px: ${violations.join(', ')}`);
  }

  async assertNoRawI18nKeys(label) {
    const bad = await this.evalJs(`(() => {
      const text = (document.body.innerText || '').replace(/\\bCR-\\d{2}\\.[a-zA-Z0-9_.]+\\.v\\d+\\b/g, '');
      const hits = [];
      const pats = [/\\bqueue\\.[a-z0-9_.]+\\b/g, /\\bentry\\.[a-z0-9_.]+\\b/g, /\\bstates\\.ui\\.[a-z0-9_.]+\\b/g, /\\b[a-z]+\\.[a-z]+\\.[a-z]+\\b/g];
      for (const p of pats) {
        const m = text.match(p);
        if (m) {
          for (const tok of m) {
            if (!tok.startsWith('v2.') && !tok.includes('example.invalid')) hits.push(tok);
          }
        }
      }
      return [...new Set(hits)].slice(0, 10);
    })()`);
    assert(Array.isArray(bad) && bad.length === 0, `${label}: raw i18n keys detected: ${JSON.stringify(bad)}`);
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
      if (r.top < h - 2 || r.top > window.innerHeight - 40) {
        el.scrollIntoView({ block: 'nearest', inline: 'nearest' });
      }
    })()`);
    await this.evalJs(`new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)))`);
    await sleep(100);
  }

  async captureScreenshot(filename, minW = 320, minH = 320) {
    await this.evalJs(`new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)))`);
    await sleep(100);
    const shot = await this.send('Page.captureScreenshot', { format: 'png', fromSurface: true });
    assert(typeof shot.data === 'string' && shot.data.length > 0, `captureScreenshot(${filename}) returned empty`);
    const buf = Buffer.from(shot.data, 'base64');
    const { width, height } = parsePngDims(buf, filename);
    assert(width >= minW && height >= minH, `${filename}: dims ${width}x${height} below ${minW}x${minH}`);
    const sha256 = crypto.createHash('sha256').update(buf).digest('hex');
    for (const [prevName, prevHash] of Object.entries(this.capturedHashes)) {
      assert(prevHash !== sha256, `duplicate screenshot SHA-256: ${filename} matches ${prevName}`);
    }
    this.capturedHashes[filename] = sha256;
    fs.mkdirSync(this.screenshotDir, { recursive: true });
    fs.writeFileSync(path.join(this.screenshotDir, filename), buf);
    console.log(`DEV30_SCREENSHOT ${filename} bytes=${buf.length} dims=${width}x${height} sha256=${sha256}`);
    return sha256;
  }

  async close() {
    for (const unsub of this.unsubs) {
      unsub();
    }
    this.unsubs = [];
    await this.browser.send('Target.closeTarget', { targetId: this.targetId }).catch(() => {});
    await this.browser.send('Target.disposeBrowserContext', { browserContextId: this.browserContextId }).catch(() => {});
  }
}

// ============================================================================
// Phase 1: Core Instance #1 (C01..C08 + PNGs 01..09)
// ============================================================================

async function runPhase1(browser, opts) {
  console.log(`DEV30_BROWSER_VERSIONS node=${process.version} chrome=${browser.browserVersion}`);
  const alphaScope = { kind: 'TENANT', tenant_id: 'proj-alpha' };
  const alphaPrimaryScope = { kind: 'TENANT', tenant_id: 'proj-alpha', resource_id: 'res-alpha-1' };
  const capturedHashes = {};

  // =========================================================================
  // CRITERION 01 & 02: App Serve/CSP + Applicant Submit -> Real PENDING Enqueue
  // PNG: 01_decision_queue.png
  // =========================================================================
  setStep('C01_SERVE_AND_SUBMIT');
  const htmlRes = await httpJson(`${opts.baseUrl}/app/`, { method: 'GET' });
  assert(htmlRes.status === 200, `C01_HTML expected 200, got ${htmlRes.status}`);
  const csp = htmlRes.headers.get('content-security-policy') || '';
  assert(csp.includes("default-src 'self'") && !csp.includes('unsafe-eval'), 'C01_CSP invalid');
  const spaRes = await httpJson(`${opts.baseUrl}/app/queue`, { method: 'GET' });
  assert(spaRes.status === 200 && (spaRes.headers.get('content-type') || '').includes('text/html'), 'C01_SPA /app/queue');
  const vendorRes = await httpJson(`${opts.baseUrl}/app/vendor/telegram-web-app.js`, { method: 'GET' });
  assert(vendorRes.status === 200 && (vendorRes.headers.get('cache-control') || '').includes('immutable'), 'C01_VENDOR');

  let applicantSubId = '';
  let applicantReqId = '';
  let approvedOpId = '';
  let overriddenOpId = '';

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
    assert(st.status === 200 && st.json?.result?.submission_id, `C02_START failed: ${st.status} ${JSON.stringify(st.json)}`);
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
    assert(sub.status === 200 && sub.json?.result?.state === 'SUBMITTED', `C02_SUBMIT failed: ${sub.status} ${JSON.stringify(sub.json)}`);
    await appPage.assertCleanRuntime('C02_APPLICANT_SUBMIT');
  } finally {
    await appPage.close();
  }
  console.log('DEV30_CRITERION_01=PASS');

  // Switch to Moderator -> open /app/queue via nav-queue -> verify submitted applicant + areq-dev30-alpha-1
  setStep('C02_QUEUE_ENQUEUE');
  const modPage = await browser.newIsolatedPage(opts.baseUrl, opts.screenshotDir, { width: 390, height: 844 }, capturedHashes);
  try {
    await modPage.loginPersona('moderator', 'home-moderator');
    const hasTg = await modPage.evalJs(`Boolean(window.Telegram && window.Telegram.WebApp)`);
    assert(hasTg, 'C02_BRIDGE vendored Telegram.WebApp missing');

    await modPage.waitForSelector('[data-testid="nav-queue"]');
    await modPage.clickWhenEnabled('[data-testid="nav-queue"]');
    await modPage.waitQueueSettled();

    // Verify live queue projection contains both seeded areq-dev30-alpha-1 and newly submitted applicant PENDING request
    const qProj = await modPage.browserContractCall(
      'CR-06.access.projection.v1',
      { request_id: randId('req'), scope: alphaScope, input: { view: 'QUEUE', state_filter: 'PENDING' } },
      { includeCsrf: false },
    );
    assert(qProj.status === 200 && Array.isArray(qProj.json?.result?.items), `C02_PROJ failed: ${qProj.status}`);
    const items = qProj.json.result.items;
    const seededItem = items.find((it) => it.request_id === SEEDED_ALPHA_REQ_ID && it.state === 'PENDING');
    const appItem = items.find(
      (it) => it.subject_id === 'subj-dev25-applicant' && it.state === 'PENDING' && it.submission_id === applicantSubId,
    );
    assert(Boolean(seededItem), `C02_SEEDED_MISSING ${SEEDED_ALPHA_REQ_ID}`);
    assert(Boolean(appItem), `C02_SUBMITTED_NOT_ENQUEUED sub=${applicantSubId} items=${JSON.stringify(items.map((x) => [x.request_id, x.subject_id, x.state]))}`);
    applicantReqId = appItem.request_id;

    await modPage.waitForSelector(`[data-testid="queue-item-${SEEDED_ALPHA_REQ_ID}"]`);
    await modPage.waitForSelector(`[data-testid="queue-item-${applicantReqId}"]`);
    await modPage.assertNoHorizontalOverflow('C02_390PX');
    await modPage.scrollBelowHeader('[data-testid="queue-counts-bar"]', { extraGap: 10 });
    await modPage.captureScreenshot('01_decision_queue.png', 320, 320);
    console.log('DEV30_CRITERION_02=PASS');

    // =========================================================================
    // CRITERION 03: Queue Filtering (PENDING / PROCESSED / ALL) & Detail Card
    // PNG: 02_request_details.png
    // =========================================================================
    setStep('C03_FILTER_AND_DETAIL');
    await modPage.clickWhenEnabled('[data-testid="queue-filter-pending"]');
    await modPage.waitQueueSettled();
    await modPage.waitForSelector(`[data-testid="queue-item-${applicantReqId}"]`);

    await modPage.clickWhenEnabled('[data-testid="queue-filter-processed"]');
    await modPage.waitQueueSettled();
    await modPage.waitForSelector('[data-testid="queue-empty-state"]');

    await modPage.clickWhenEnabled('[data-testid="queue-filter-all"]');
    await modPage.waitQueueSettled();
    await modPage.clickWhenEnabled(`[data-testid="queue-open-${SEEDED_ALPHA_REQ_ID}"]`);
    await modPage.waitForSelector('[data-testid="queue-detail-card"]');
    await modPage.waitForSelector('[data-testid="queue-approve-open"]');
    await modPage.scrollBelowHeader('[data-testid="queue-detail-card"]', { extraGap: 10 });
    await modPage.captureScreenshot('02_request_details.png', 320, 320);
    console.log('DEV30_CRITERION_03=PASS');

    // =========================================================================
    // CRITERION 04: Approve Confirmation, Real Decide + Operation Read & No Fake Telegram Presence
    // PNGs: 03_approve_confirmation.png, 04_approved_request.png
    // =========================================================================
    setStep('C04_APPROVE_FLOW');
    await modPage.clickWhenEnabled('[data-testid="queue-approve-open"]');
    await modPage.waitForSelector('[data-testid="queue-approve-dialog"]');
    await modPage.fillTextField('[data-testid="queue-approve-reason"]', APPROVE_REASON);
    await modPage.scrollBelowHeader('[data-testid="queue-approve-dialog"]', { extraGap: 12 });
    await modPage.captureScreenshot('03_approve_confirmation.png', 320, 320);

    await modPage.clickWhenEnabled('[data-testid="queue-approve-confirm"]');
    await modPage.waitForSelector('[data-testid="queue-action-success"]');
    await modPage.waitForCondition(
      `!document.querySelector('[data-testid="queue-approve-dialog"]') && Boolean(document.querySelector('[data-testid="queue-approved-not-present-note"]'))`,
      'approved state settled with non-present Telegram note',
      15_000,
    );
    await modPage.clickWhenEnabled('[data-testid="queue-refresh-operation-btn"]');
    await sleep(250);

    const detApproved = await modPage.browserContractCall(
      'CR-06.access.projection.v1',
      {
        request_id: randId('req'),
        scope: alphaPrimaryScope,
        input: { view: 'DETAIL', resource_id: 'res-alpha-1', access_request_id: SEEDED_ALPHA_REQ_ID },
      },
      { includeCsrf: false },
    );
    const selApp = detApproved.json?.result?.selected;
    assert(
      detApproved.status === 200
        && selApp?.state === 'APPROVED'
        && Number(selApp?.version) >= 2
        && selApp?.telegram_observation !== 'PRESENT'
        && Boolean(selApp?.operation?.operation_id),
      `C04_APPROVE_DETAIL invalid: ${JSON.stringify(selApp)}`,
    );
    approvedOpId = selApp.operation.operation_id;

    const opRead = await modPage.browserContractCall(
      'CR-10.operation.read.v1',
      { request_id: randId('req'), scope: alphaPrimaryScope, input: { operation_id: approvedOpId } },
      { includeCsrf: false },
    );
    assert(opRead.status === 200 && opRead.json?.result?.operation_id === approvedOpId, `C04_OP_READ failed: ${opRead.status}`);

    const tgAxisText = await modPage.textOf('[data-testid="queue-axis-telegram"]');
    assert(Boolean(tgAxisText && !/PRESENT|В группе|Подтверждено в чате/i.test(tgAxisText)), `C04_TG_OBS falsely PRESENT: ${tgAxisText}`);
    await modPage.scrollBelowHeader('[data-testid="queue-detail-card"]', { extraGap: 10 });
    await modPage.captureScreenshot('04_approved_request.png', 320, 320);
    console.log('DEV30_CRITERION_04=PASS');

    // =========================================================================
    // CRITERION 05: Stale CAS 409 VERSION_CONFLICT + Decline with Reason
    // PNGs: 05_decline_confirmation.png, 06_declined_request.png
    // =========================================================================
    setStep('C05_DECLINE_AND_CAS');
    await modPage.clickWhenEnabled(`[data-testid="queue-open-${applicantReqId}"]`);
    await modPage.waitForSelector('[data-testid="queue-decline-open"]');

    // Stale expected_version -> 409 VERSION_CONFLICT
    const staleDecide = await modPage.browserContractCall(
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
    assert(
      staleDecide.status === 409 && staleDecide.json?.code === 'VERSION_CONFLICT',
      `C05_CAS expected 409 VERSION_CONFLICT, got ${staleDecide.status} ${staleDecide.json?.code}`,
    );

    await modPage.clickWhenEnabled('[data-testid="queue-decline-open"]');
    await modPage.waitForSelector('[data-testid="queue-decline-dialog"]');
    await modPage.fillTextField('[data-testid="queue-decline-reason"]', DECLINE_REASON);
    await modPage.scrollBelowHeader('[data-testid="queue-decline-dialog"]', { extraGap: 12 });
    await modPage.captureScreenshot('05_decline_confirmation.png', 320, 320);

    await modPage.clickWhenEnabled('[data-testid="queue-decline-confirm"]');
    await modPage.waitForSelector('[data-testid="queue-action-success"]');
    await modPage.waitForCondition(
      `(() => {
        if (document.querySelector('[data-testid="queue-decline-dialog"]')) return false;
        const txt = document.querySelector('[data-testid="queue-detail-card"]')?.textContent || '';
        return txt.includes(${JSON.stringify(DECLINE_REASON)});
      })()`,
      'declined state and reason visible',
      15_000,
    );
    await modPage.scrollBelowHeader('[data-testid="queue-detail-card"]', { extraGap: 10 });
    await modPage.captureScreenshot('06_declined_request.png', 320, 320);
    console.log('DEV30_CRITERION_05=PASS');

    // =========================================================================
    // CRITERION 08 (Part 1): Moderator CANNOT Override (UI hidden + API 403)
    // =========================================================================
    setStep('C08_ROLE_ISOLATION');
    const modHasOverrideUi = await modPage.evalJs(`Boolean(document.querySelector('[data-testid="queue-override-panel"]'))`);
    assert(!modHasOverrideUi, 'C08_MOD_OVERRIDE_UI must be hidden for Moderator');

    const modOverrideDeny = await modPage.browserContractCall(
      'CR-07.request.override.v1',
      {
        request_id: randId('req'),
        scope: alphaPrimaryScope,
        input: { request_id: applicantReqId, decision: 'APPROVE', reason: 'Moderator unauthorized override attempt' },
        idempotency_key: randId('idem'),
        expected_version: 2,
      },
      { expectError: true },
    );
    assert(
      modOverrideDeny.status === 403 && modOverrideDeny.json?.code === 'FORBIDDEN',
      `C08_MOD_OVERRIDE expected 403 FORBIDDEN, got ${modOverrideDeny.status} ${modOverrideDeny.json?.code}`,
    );

    await modPage.assertCleanRuntime('C02_05_08_MODERATOR');
    await modPage.assertNoSecretLeaks('C02_05_08_MODERATOR');
  } finally {
    await modPage.close();
  }

  // CRITERION 08 (Part 2): Member & Applicant denied queue (403 + queue-forbidden-state), Member tests CR-06 request/cancel, Foreign owner isolated
  const memberPage = await browser.newIsolatedPage(opts.baseUrl, opts.screenshotDir, { width: 390, height: 844 }, capturedHashes);
  try {
    await memberPage.loginPersona('member', 'home-member');
    // Exercise CR-06.access.request.v1 + CR-06.access.cancel.v1 on res-alpha-channel (keeps res-alpha-basic empty!)
    const reqAdd = await memberPage.browserContractCall('CR-06.access.request.v1', {
      request_id: randId('req'),
      scope: { kind: 'TENANT', tenant_id: 'proj-alpha', resource_id: 'res-alpha-channel' },
      input: { resource_id: 'res-alpha-channel', kind: 'ADDITIONAL' },
      idempotency_key: randId('idem'),
      expected_version: 1,
    });
    assert(
      reqAdd.status === 200 && reqAdd.json?.result?.state === 'PENDING' && Boolean(reqAdd.json?.result?.id),
      `C08_MEMBER_REQ failed: ${reqAdd.status} ${JSON.stringify(reqAdd.json)}`,
    );
    const cancAdd = await memberPage.browserContractCall('CR-06.access.cancel.v1', {
      request_id: randId('req'),
      scope: { kind: 'TENANT', tenant_id: 'proj-alpha', resource_id: 'res-alpha-channel' },
      input: { request_id: reqAdd.json.result.id },
      idempotency_key: randId('idem'),
      expected_version: Number(reqAdd.json.result.version || 1),
    });
    assert(
      cancAdd.status === 200 && cancAdd.json?.result?.state === 'CANCELLED' && Number(cancAdd.json?.result?.version) >= 2,
      `C08_MEMBER_CANCEL failed: ${cancAdd.status} ${JSON.stringify(cancAdd.json)}`,
    );

    const memListDeny = await memberPage.browserContractCall(
      'CR-06.access.list.v1',
      { request_id: randId('req'), scope: alphaScope, input: { page: { limit: 20 } } },
      { includeCsrf: false, expectError: true },
    );
    assert(memListDeny.status === 403, `C08_MEMBER_LIST expected 403, got ${memListDeny.status}`);
    memberPage.allowExpectedNetworkErrors = true;
    try {
      await memberPage.navigate('/app/queue');
      await memberPage.waitForSelector('[data-testid="queue-forbidden-state"]');
    } finally {
      memberPage.allowExpectedNetworkErrors = false;
    }
    await memberPage.assertCleanRuntime('C08_MEMBER');
  } finally {
    await memberPage.close();
  }

  const appDenyPage = await browser.newIsolatedPage(opts.baseUrl, opts.screenshotDir, { width: 390, height: 844 }, capturedHashes);
  try {
    await appDenyPage.loginPersona('applicant', 'home-applicant');
    const appListDeny = await appDenyPage.browserContractCall(
      'CR-06.access.list.v1',
      { request_id: randId('req'), scope: alphaScope, input: { page: { limit: 20 } } },
      { includeCsrf: false, expectError: true },
    );
    assert(appListDeny.status === 403, `C08_APPLICANT_LIST expected 403, got ${appListDeny.status}`);
    appDenyPage.allowExpectedNetworkErrors = true;
    try {
      await appDenyPage.navigate('/app/queue');
      await appDenyPage.waitForSelector('[data-testid="queue-forbidden-state"]');
    } finally {
      appDenyPage.allowExpectedNetworkErrors = false;
    }
    await appDenyPage.assertCleanRuntime('C08_APPLICANT');
  } finally {
    await appDenyPage.close();
  }

  const foreignPage = await browser.newIsolatedPage(opts.baseUrl, opts.screenshotDir, { width: 390, height: 844 }, capturedHashes);
  try {
    await foreignPage.loginPersona('foreign_owner', 'home-owner');
    const fProj = await foreignPage.browserContractCall(
      'CR-06.access.projection.v1',
      { request_id: randId('req'), scope: alphaScope, input: { view: 'QUEUE' } },
      { includeCsrf: false, expectError: true },
    );
    assert(fProj.status === 403 || fProj.status === 404, `C08_FOREIGN_PROJ expected 403/404, got ${fProj.status}`);
    const fList = await foreignPage.browserContractCall(
      'CR-06.access.list.v1',
      { request_id: randId('req'), scope: alphaScope, input: { page: { limit: 20 } } },
      { includeCsrf: false, expectError: true },
    );
    assert(fList.status === 403 || fList.status === 404, `C08_FOREIGN_LIST expected 403/404, got ${fList.status}`);
  } finally {
    await foreignPage.close();
  }
  console.log('DEV30_CRITERION_08=PASS');

  // =========================================================================
  // CRITERION 06: Owner Override + Immutable Decision History
  // PNGs: 07_owner_override.png, 08_decision_history.png
  // =========================================================================
  setStep('C06_OWNER_OVERRIDE');
  const ownerPage = await browser.newIsolatedPage(opts.baseUrl, opts.screenshotDir, { width: 390, height: 844 }, capturedHashes);
  try {
    await ownerPage.loginPersona('owner', 'home-owner');
    await ownerPage.waitForSelector('[data-testid="nav-queue"]');
    await ownerPage.clickWhenEnabled('[data-testid="nav-queue"]');
    await ownerPage.waitQueueSettled();

    await ownerPage.clickWhenEnabled(`[data-testid="queue-open-${applicantReqId}"]`);
    await ownerPage.waitForSelector('[data-testid="queue-override-panel"]');
    await ownerPage.clickWhenEnabled('[data-testid="queue-override-target-approve"]');
    await ownerPage.fillTextField('[data-testid="queue-override-reason"]', OVERRIDE_REASON);
    await ownerPage.scrollBelowHeader('[data-testid="queue-override-panel"]', { extraGap: 10 });
    await ownerPage.captureScreenshot('07_owner_override.png', 320, 320);

    await ownerPage.clickWhenEnabled('[data-testid="queue-override-confirm"]');
    await ownerPage.waitForSelector('[data-testid="queue-action-success"]');
    await ownerPage.waitForSelector('[data-testid="queue-detail-overridden-badge"]');
    await ownerPage.waitForCondition(
      `document.querySelectorAll('[data-testid="queue-history-list"] > li').length >= 3`,
      'immutable decision history >= 3 entries',
      15_000,
    );

    const detOver = await ownerPage.browserContractCall(
      'CR-06.access.projection.v1',
      {
        request_id: randId('req'),
        scope: alphaPrimaryScope,
        input: { view: 'DETAIL', resource_id: 'res-alpha-1', access_request_id: applicantReqId },
      },
      { includeCsrf: false },
    );
    const selOver = detOver.json?.result?.selected;
    assert(
      detOver.status === 200
        && selOver?.state === 'APPROVED'
        && selOver?.overridden === true
        && Number(selOver?.version) >= 3
        && selOver?.telegram_observation !== 'PRESENT'
        && Array.isArray(selOver?.history)
        && selOver.history.some((h) => h.action === 'INITIAL_DECIDE' && h.to_state === 'DECLINED')
        && selOver.history.some((h) => h.action === 'OWNER_OVERRIDE' && h.to_state === 'APPROVED'),
      `C06_OVERRIDE_HISTORY invalid: ${JSON.stringify(selOver)}`,
    );
    overriddenOpId = selOver.operation?.operation_id || '';
    assert(overriddenOpId.length > 0, 'C06 missing linked override operation_id');

    await ownerPage.scrollBelowHeader('[data-testid="queue-history-list"]', { extraGap: 12 });
    await ownerPage.captureScreenshot('08_decision_history.png', 320, 320);
    await ownerPage.assertCleanRuntime('C06_OWNER');
    await ownerPage.assertNoSecretLeaks('C06_OWNER');
    console.log('DEV30_CRITERION_06=PASS');
  } finally {
    await ownerPage.close();
  }

  // =========================================================================
  // CRITERION 07: Applicant Sees Live Decision Status on CommunityHome & OnboardingStatus
  // PNG: 09_applicant_status.png
  // =========================================================================
  setStep('C07_APPLICANT_STATUS');
  const appStatusPage = await browser.newIsolatedPage(opts.baseUrl, opts.screenshotDir, { width: 390, height: 844 }, capturedHashes);
  try {
    await appStatusPage.loginPersona('applicant', 'home-applicant');
    await appStatusPage.clickWhenEnabled('[data-testid="nav-community"]');
    await appStatusPage.waitForSelector('[data-testid="onb-ws-community-select"]', 15_000);
    await appStatusPage.selectOptionWhenPresent('[data-testid="onb-ws-community-select"]', 'comm-alpha');
    await appStatusPage.waitForSelector('[data-testid="community-personal-decision-badge"]', 15_000);
    await appStatusPage.waitForSelector('[data-testid="community-personal-decision-reason"]');
    await appStatusPage.waitForSelector('[data-testid="community-personal-decision-next-step"]');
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

    assert(
      Boolean(decBadge && /одобрена|Approved/i.test(decBadge) && /пересмотрено владельцем|Owner override/i.test(decBadge)),
      `C07_DECISION_BADGE mismatch: ${decBadge}`,
    );
    assert(Boolean(decReason && decReason.includes(OVERRIDE_REASON)), `C07_DECISION_REASON mismatch: ${decReason}`);
    assert(Boolean(decNext && decNext.length > 10), `C07_NEXT_STEP missing: ${decNext}`);
    assert(Boolean(obsBadge && !/PRESENT|Подтверждено в чате/i.test(obsBadge)), `C07_OBS falsely PRESENT: ${obsBadge}`);

    await appStatusPage.scrollBelowHeader('[data-testid="onb-status-decision-badge"]', { extraGap: 12 });
    await appStatusPage.captureScreenshot('09_applicant_status.png', 320, 320);
    await appStatusPage.assertCleanRuntime('C07_APPLICANT_STATUS');
    await appStatusPage.assertNoSecretLeaks('C07_APPLICANT_STATUS');
    console.log('DEV30_CRITERION_07=PASS');
  } finally {
    await appStatusPage.close();
  }

  fs.mkdirSync(path.dirname(opts.stateFile), { recursive: true });
  fs.writeFileSync(
    opts.stateFile,
    JSON.stringify({
      applicantSubId,
      applicantReqId,
      seededAlphaReqId: SEEDED_ALPHA_REQ_ID,
      approvedOpId,
      overriddenOpId,
      capturedHashes,
    }),
    { mode: 0o600 },
  );
}

// ============================================================================
// Phase 2: Core Instance #2 on Fresh Port After SIGTERM Restart (C09..C10 + PNGs 10..13)
// ============================================================================

async function runPhase2(browser, opts) {
  setStep('C09_RESTART_DURABILITY');
  assert(fs.existsSync(opts.stateFile), 'Phase 2 requires state file from Phase 1');
  const persisted = JSON.parse(fs.readFileSync(opts.stateFile, 'utf8'));
  const alphaScope = { kind: 'TENANT', tenant_id: 'proj-alpha' };
  const alphaPrimaryScope = { kind: 'TENANT', tenant_id: 'proj-alpha', resource_id: 'res-alpha-1' };
  const capturedHashes = { ...(persisted.capturedHashes || {}) };

  const ownerPage = await browser.newIsolatedPage(opts.baseUrl, opts.screenshotDir, { width: 390, height: 844 }, capturedHashes);
  try {
    await ownerPage.loginPersona('owner', 'home-owner');

    // Verify overridden applicant request & full immutable history persisted across SIGTERM restart
    const detOverPost = await ownerPage.browserContractCall(
      'CR-06.access.projection.v1',
      {
        request_id: randId('req'),
        scope: alphaPrimaryScope,
        input: { view: 'DETAIL', resource_id: 'res-alpha-1', access_request_id: persisted.applicantReqId },
      },
      { includeCsrf: false },
    );
    const selOver = detOverPost.json?.result?.selected;
    assert(
      detOverPost.status === 200
        && selOver?.state === 'APPROVED'
        && selOver?.overridden === true
        && Number(selOver?.version) >= 3
        && selOver?.telegram_observation !== 'PRESENT'
        && Array.isArray(selOver?.history)
        && selOver.history.length >= 3
        && selOver.history.some((h) => h.action === 'INITIAL_DECIDE' && h.to_state === 'DECLINED')
        && selOver.history.some((h) => h.action === 'OWNER_OVERRIDE' && h.to_state === 'APPROVED'),
      `C09_OVERRIDE_DURABILITY mismatch: ${JSON.stringify(selOver)}`,
    );

    // Verify seeded approved request & linked operation survived restart
    const detAppPost = await ownerPage.browserContractCall(
      'CR-06.access.projection.v1',
      {
        request_id: randId('req'),
        scope: alphaPrimaryScope,
        input: { view: 'DETAIL', resource_id: 'res-alpha-1', access_request_id: persisted.seededAlphaReqId },
      },
      { includeCsrf: false },
    );
    assert(
      detAppPost.status === 200
        && detAppPost.json?.result?.selected?.state === 'APPROVED'
        && detAppPost.json?.result?.selected?.telegram_observation !== 'PRESENT',
      `C09_APPROVED_DURABILITY mismatch: ${JSON.stringify(detAppPost.json)}`,
    );
    const opPost = await ownerPage.browserContractCall(
      'CR-10.operation.read.v1',
      { request_id: randId('req'), scope: alphaPrimaryScope, input: { operation_id: persisted.approvedOpId } },
      { includeCsrf: false },
    );
    assert(opPost.status === 200 && opPost.json?.result?.operation_id === persisted.approvedOpId, `C09_OP_DURABILITY failed: ${opPost.status}`);

    // Re-authenticate Applicant against Core Instance #2 and verify SELF decision status persisted
    const appCheckPage = await browser.newIsolatedPage(opts.baseUrl, opts.screenshotDir, { width: 390, height: 844 }, capturedHashes);
    try {
      await appCheckPage.loginPersona('applicant', 'home-applicant');
      const selfPost = await appCheckPage.browserContractCall(
        'CR-04.onboarding.projection.v1',
        { request_id: randId('req'), scope: alphaScope, input: { community_id: 'comm-alpha', view: 'SELF' } },
        { includeCsrf: false },
      );
      assert(
        selfPost.status === 200
          && selfPost.json?.result?.decision_state === 'APPROVED'
          && selfPost.json?.result?.decision_overridden === true
          && selfPost.json?.result?.self?.membership_observation !== 'PRESENT',
        `C09_SELF_DURABILITY mismatch: ${JSON.stringify(selfPost.json?.result)}`,
      );
      await appCheckPage.assertCleanRuntime('C09_APPLICANT_POST_RESTART');
    } finally {
      await appCheckPage.close();
    }
    console.log('DEV30_CRITERION_09=PASS');

    // =========================================================================
    // CRITERION 10: Empty Queue, 320px Mobile, 1280px Desktop, EN Locale, Offline & Matrix
    // PNGs: 10_empty_queue.png, 11_mobile_320px.png, 12_desktop_queue.png, 13_english_queue.png
    // =========================================================================
    setStep('C10_EMPTY_RESPONSIVE_EN');
    await ownerPage.clickWhenEnabled('[data-testid="nav-queue"]');
    await ownerPage.waitQueueSettled();

    // 10_empty_queue.png on res-alpha-basic (0 requests)
    await ownerPage.selectOptionWhenPresent('[data-testid="queue-resource-select"]', 'res-alpha-basic');
    await ownerPage.waitQueueSettled();
    await ownerPage.waitForSelector('[data-testid="queue-empty-state"]');
    await ownerPage.scrollBelowHeader('[data-testid="queue-empty-state"]', { extraGap: 12 });
    await ownerPage.captureScreenshot('10_empty_queue.png', 320, 320);

    // Reset to ALL and open overridden applicant request
    await ownerPage.selectOptionWhenPresent('[data-testid="queue-resource-select"]', 'ALL');
    await ownerPage.waitQueueSettled();
    await ownerPage.clickWhenEnabled(`[data-testid="queue-open-${persisted.applicantReqId}"]`);
    await ownerPage.waitForSelector('[data-testid="queue-detail-card"]');

    // 11_mobile_320px.png at 320x640 with strict scrollWidth + select/card bounding rect checks
    await ownerPage.setViewport(320, 640);
    await sleep(140);
    await ownerPage.assertNoHorizontalOverflow('C10_320PX');
    await ownerPage.assertTouchTargets('C10_320PX');
    await ownerPage.scrollBelowHeader('[data-testid="queue-resource-select"]', { extraGap: 10 });
    await ownerPage.captureScreenshot('11_mobile_320px.png', 320, 320);

    // 12_desktop_queue.png at 1280x800 + prefers-reduced-motion + Tab traversal
    await ownerPage.setViewport(1280, 800);
    await sleep(150);
    await ownerPage.assertNoHorizontalOverflow('C10_DESKTOP');
    await ownerPage.send('Emulation.setEmulatedMedia', {
      features: [{ name: 'prefers-reduced-motion', value: 'reduce' }],
    });
    const reducedOk = await ownerPage.evalJs(`window.matchMedia('(prefers-reduced-motion: reduce)').matches`);
    assert(reducedOk, 'C10_REDUCED_MOTION failed');
    await ownerPage.evalJs(`document.body.focus()`);
    const focused = [];
    for (let i = 0; i < 6; i += 1) {
      await ownerPage.send('Input.dispatchKeyEvent', { type: 'keyDown', key: 'Tab', code: 'Tab', windowsVirtualKeyCode: 9 });
      await ownerPage.send('Input.dispatchKeyEvent', { type: 'keyUp', key: 'Tab', code: 'Tab', windowsVirtualKeyCode: 9 });
      const active = await ownerPage.evalJs(`document.activeElement?.getAttribute('data-testid') || document.activeElement?.tagName || ''`);
      if (active) focused.push(active);
    }
    assert(new Set(focused).size >= 2, `C10_TAB_FOCUS insufficient: ${JSON.stringify(focused)}`);
    await ownerPage.evalJs(`window.scrollTo(0, 0)`);
    await sleep(120);
    await ownerPage.captureScreenshot('12_desktop_queue.png', 1200, 600);
    await ownerPage.send('Emulation.setEmulatedMedia', { features: [] });

    // 13_english_queue.png at 390x844 in EN locale
    await ownerPage.setViewport(390, 844);
    await sleep(140);
    await ownerPage.clickWhenEnabled('[data-testid="lang-quick-toggle"]');
    await ownerPage.waitForCondition(
      `(() => { const t = document.querySelector('[data-testid="decision-queue-view"]')?.textContent || ''; return /Access Decision Queue/i.test(t); })()`,
      'EN locale queue heading',
      10_000,
    );
    await ownerPage.waitForCondition(
      `(() => { const b = document.querySelector('[data-testid="lang-quick-toggle"]'); return Boolean(b && !b.disabled); })()`,
      'lang-quick-toggle settled',
      10_000,
    );
    await ownerPage.clickWhenEnabled('[data-testid="queue-refresh-btn"]');
    await ownerPage.waitQueueSettled();
    await ownerPage.assertNoRawI18nKeys('C10_EN');
    const enChrome = await ownerPage.evalJs(`(() => {
      const hdr = document.querySelector('[data-testid="decision-queue-view"] > header')?.textContent || '';
      const badges = [...document.querySelectorAll('[data-testid="decision-queue-view"] .status-badge')].map((e) => e.textContent || '').join(' ');
      return hdr + ' ' + badges;
    })()`);
    assert(Boolean(enChrome && !/[А-Яа-яЁё]/.test(enChrome)), `C10_EN Cyrillic leakage: ${String(enChrome).slice(0, 200)}`);
    await ownerPage.assertNoHorizontalOverflow('C10_EN_390PX');
    await ownerPage.scrollBelowHeader('[data-testid="decision-queue-view"]', { extraGap: 8 });
    await ownerPage.captureScreenshot('13_english_queue.png', 320, 320);

    // CDP offline banner verification
    ownerPage.allowExpectedNetworkErrors = true;
    try {
      await ownerPage.send('Network.emulateNetworkConditions', {
        offline: true,
        latency: 0,
        downloadThroughput: 0,
        uploadThroughput: 0,
      });
      await ownerPage.clickWhenEnabled('[data-testid="queue-refresh-btn"]');
      await ownerPage.waitForSelector('[data-testid="queue-offline-banner"]', 12_000);
    } finally {
      await ownerPage.send('Network.emulateNetworkConditions', {
        offline: false,
        latency: 0,
        downloadThroughput: -1,
        uploadThroughput: -1,
      });
      ownerPage.allowExpectedNetworkErrors = false;
    }

    await ownerPage.assertCleanRuntime('C09_10_OWNER');
    await ownerPage.assertNoSecretLeaks('C09_10_OWNER');
  } finally {
    await ownerPage.close();
  }

  // Verify 13/13 distinct validated PNGs & emit DEV30_QUEUE_MATRIX_JSON
  for (const name of REQUIRED_SCREENSHOTS) {
    assert(Boolean(capturedHashes[name]), `C10_PNG_MISSING hash for ${name}`);
    assert(fs.existsSync(path.join(opts.screenshotDir, name)), `C10_PNG_DISK missing ${name}`);
  }
  const uniqueCount = new Set(Object.values(capturedHashes)).size;
  assert(uniqueCount === 13, `C10_PNG_DISTINCT expected 13 distinct SHA-256 hashes, got ${uniqueCount}`);

  const queueMatrix = {
    features: {
      'FC-ACCESS-QUEUE': 'PASS',
      'FC-ACCESS-DECIDE': 'PASS',
      'FC-ACCESS-OVERRIDE': 'PASS',
    },
    restart_persisted: true,
    steps_count: 10,
    matrix: {
      c01_product_build_serve_csp: true,
      c02_onboarding_submit_enqueues_pending: true,
      c03_queue_filters_and_detail_card: true,
      c04_approve_decide_operation_no_fake_telegram: true,
      c05_stale_cas_conflict_and_decline_reason: true,
      c06_owner_override_and_immutable_history: true,
      c07_applicant_status_decision_independent_telegram: true,
      c08_role_capability_and_tenant_isolation: true,
      c09_pg_restart_durability_fresh_port: true,
      c10_empty_320px_1280px_en_offline_13_pngs: true,
    },
  };
  console.log(`DEV30_QUEUE_MATRIX_JSON=${JSON.stringify(queueMatrix)}`);
  console.log('DEV30_CRITERION_10=PASS');
  console.log('TELEGRAM_LIVE_GUI_NOT_RUN=true');
}

async function main() {
  const opts = parseArgs(process.argv);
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
  console.error(`DEV30_BROWSER_FAIL: ${currentStepTag}: ${msg}`);
  process.exit(1);
});
