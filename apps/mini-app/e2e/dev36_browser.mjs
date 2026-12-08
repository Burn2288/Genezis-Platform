#!/usr/bin/env node
/**
 * DEV-36 Combined Functional Support, Appeals, OP Handoff/JIT, Voluntary Profile,
 * Global Handle Registry & Freemium Plans Browser E2E (`dev36_browser.mjs`).
 *
 * Pure Node 22.14.0 ESM (zero npm dependencies).
 * Exercises all 10 DEV-36 scenarios (`C01`–`C10`) and all 24 portal features across
 * `/app/support`, `/app/profile`, and `/app/plans` against real `--release genezis-core`
 * + isolated TLS PostgreSQL across a real `SIGTERM` Core restart onto a fresh loopback
 * port, capturing 10 distinct validated clean PNG screenshots.
 */

import crypto from 'node:crypto';
import fs from 'node:fs';
import net from 'node:net';
import path from 'node:path';
import process from 'node:process';
import { spawn } from 'node:child_process';

const PNG_MAGIC = Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]);
const VENDOR_TG_JS_BYTES = 127770;
const INTERNAL_NOTE_CANARY = 'INTERNAL_MOD_NOTE_ONLY_TEAM_DEV36';

const REQUIRED_SCREENSHOTS = [
  '01_support_workspace.png',
  '02_support_lifecycle.png',
  '03_support_appeal.png',
  '04_op_case_diagnostics.png',
  '05_profile_privacy.png',
  '06_handle_registry.png',
  '07_plans_entitlements.png',
  '08_mobile_320px.png',
  '09_desktop_portal.png',
  '10_english_portal.png',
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
    phase: process.env.DEV36_PHASE === 'phase2' ? 2 : 1,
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
    process.env.DEV36_CHROME_BIN,
    process.env.DEV36_TEST_CHROME_BIN,
    process.env.DEV35_CHROME_BIN,
    process.env.DEV34_CHROME_BIN,
    process.env.DEV33_CHROME_BIN,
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

  async mintStepUpProof(tenantId, intentCommandId, intentTargetId) {
    const scope = { kind: 'TENANT', tenant_id: tenantId };
    const intentId = randId('intent-prt');
    const challengeId = randId('chg-prt');
    const startInput = {
      intent_id: intentId,
      challenge_id: challengeId,
    };
    if (intentCommandId) startInput.intent_command_id = intentCommandId;
    if (intentTargetId) startInput.intent_target_id = intentTargetId;
    const startRes = await this.browserContractCall('CR-14.assurance.browser.start.v1', {
      request_id: randId('req-su-s'),
      scope,
      input: startInput,
      idempotency_key: randId('idem-su-s'),
      expected_version: 1,
    });
    assert(
      startRes.status === 200 && typeof startRes.json?.result?.authorization_url === 'string',
      `stepup start failed: ${startRes.status}`,
    );
    const u = new URL(startRes.json.result.authorization_url, 'http://127.0.0.1');
    const handoffId = u.searchParams.get('handoff_id') || '';
    const stateNonce = u.searchParams.get('state_nonce') || '';
    const browserReceiptId = u.searchParams.get('browser_receipt_id') || '';
    assert(
      handoffId.length > 0 && stateNonce.length > 0 && browserReceiptId.length > 0,
      'stepup handoff params missing',
    );

    const compRes = await this.browserContractCall('CR-14.assurance.browser.complete.v1', {
      request_id: randId('req-su-c'),
      scope,
      input: {
        handoff_id: handoffId,
        browser_receipt_id: browserReceiptId,
        state_nonce: stateNonce,
      },
      idempotency_key: randId('idem-su-c'),
      expected_version: Math.max(1, Number(startRes.json.result.version || 1)),
    });
    assert(
      compRes.status === 200 && typeof compRes.json?.result?.factor_receipt_id === 'string',
      `stepup complete failed: ${compRes.status}`,
    );

    const estInput = {
      challenge_id: compRes.json.result.challenge_id || challengeId,
      factor_receipt_id: compRes.json.result.factor_receipt_id,
      require_approval: false,
    };
    if (intentCommandId) estInput.intent_command_id = intentCommandId;
    if (intentTargetId) estInput.intent_target_id = intentTargetId;
    const estRes = await this.browserContractCall('CR-14.assurance.establish.v1', {
      request_id: randId('req-su-e'),
      scope,
      input: estInput,
      idempotency_key: randId('idem-su-e'),
      expected_version: 1,
    });
    assert(
      estRes.status === 200 && typeof estRes.json?.result?.reference_id === 'string',
      `stepup establish failed: ${estRes.status}`,
    );
    return estRes.json.result.reference_id;
  }

  async waitSupportSettled() {
    await this.waitForCondition(
      `!document.querySelector('[data-testid="support-loading-state"]') && Boolean(document.querySelector('[data-testid="support-view"]')) && Boolean(document.querySelector('[data-testid="support-tickets-panel"]')) && Boolean(document.querySelector('[data-testid="support-op-panel"]'))`,
      'support view settled',
      18_000,
    );
    await sleep(120);
  }

  async waitProfileSettled() {
    await this.waitForCondition(
      `!document.querySelector('[data-testid="profile-loading-state"]') && Boolean(document.querySelector('[data-testid="profile-view"]')) && Boolean(document.querySelector('[data-testid="profile-privacy-panel"]')) && Boolean(document.querySelector('[data-testid="handle-registry-panel"]'))`,
      'profile view settled',
      18_000,
    );
    await sleep(120);
  }

  async waitPlansSettled() {
    await this.waitForCondition(
      `!document.querySelector('[data-testid="plans-loading-state"]') && Boolean(document.querySelector('[data-testid="plans-view"]')) && Boolean(document.querySelector('[data-testid="plans-entitlements-panel"]'))`,
      'plans view settled',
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
        ['DEV35', 'TEST:'].join('_') + '|' +
        ['DEV36', 'TEST:'].join('_') + '|' +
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
    assert(m.boxViolations.length === 0, `${label}: box overflow: ${m.boxViolations.join(', ')}`);
    assert(m.touchViolations.length === 0, `${label}: touch target <44px: ${m.touchViolations.join(', ')}`);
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
    await sleep(160);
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
    console.log(`DEV36_SCREENSHOT ${filename} width=${dims.width} height=${dims.height} bytes=${buf.length} sha256=${sha}`);
  }

  async close() {
    for (const u of this.unsubs) u();
    await this.browser.send('Target.closeTarget', { targetId: this.targetId }).catch(() => {});
    await this.browser.send('Target.disposeBrowserContext', { browserContextId: this.browserContextId }).catch(() => {});
  }
}

// ============================================================================
// Phase 1: Core Instance #1 (C01..C07 Part 1 + PNGs 01..07)
// ============================================================================

async function runPhase1(browser, opts) {
  const capturedHashes = {};
  const alphaScope = { kind: 'TENANT', tenant_id: 'proj-alpha' };

  console.log(`DEV36_BROWSER_VERSIONS node=${process.version} chrome=${browser.browserVersion}`);

  // --------------------------------------------------------------------------
  // C01: Delivery, CSP, SPA Deep-Links, Support Workspace & Role-Free RBAC
  // --------------------------------------------------------------------------
  setStep('C01_HTTP_DELIVERY');
  const appRes = await httpJson(`${opts.baseUrl}/app/`);
  assert(appRes.status === 200 && appRes.text.includes('id="root"'), `C01 /app/ failed: ${appRes.status}`);
  const csp = appRes.headers.get('content-security-policy') || '';
  assert(csp.includes("default-src 'self'"), `C01 missing default-src self CSP: ${csp}`);
  assert(!csp.includes("script-src 'self' 'unsafe-inline'"), `C01 unsafe-inline script CSP: ${csp}`);

  for (const deepRoute of ['/app/support', '/app/profile', '/app/plans']) {
    const dr = await httpJson(`${opts.baseUrl}${deepRoute}`);
    assert(dr.status === 200 && dr.text.includes('id="root"'), `C01 deep-link ${deepRoute} failed: ${dr.status}`);
  }

  const tgRes = await fetch(`${opts.baseUrl}/app/vendor/telegram-web-app.js`);
  const tgBuf = Buffer.from(await tgRes.arrayBuffer());
  assert(tgRes.status === 200 && tgBuf.length === VENDOR_TG_JS_BYTES, `C01 vendor tg js mismatch: ${tgRes.status} ${tgBuf.length}`);
  assert((tgRes.headers.get('cache-control') || '').includes('immutable'), 'C01 vendor tg js missing immutable cache-control');

  // RBAC isolation checks: applicant (no membership -> 404/403), foreign_owner (proj-beta -> 404 on proj-alpha)
  setStep('C01_RBAC_APPLICANT');
  const applicantPage = await browser.newIsolatedPage(opts.baseUrl, opts.screenshotDir, { width: 390, height: 844 }, capturedHashes);
  try {
    await applicantPage.loginSyntheticApi('applicant');
    const ar = await applicantPage.browserContractCall(
      'CR-19.portal.projection.v1',
      { request_id: randId('req-app'), scope: alphaScope, input: {} },
      { includeCsrf: false, expectError: true },
    );
    assert(ar.status === 404 || ar.status === 403, `C01 applicant expected 404/403 on proj-alpha, got ${ar.status}`);
  } finally {
    await applicantPage.close();
  }

  setStep('C01_RBAC_FOREIGN');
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

  // Keep memberPage and modPage open through C01..C04
  const memberPage = await browser.newIsolatedPage(opts.baseUrl, opts.screenshotDir, { width: 390, height: 844 }, capturedHashes);
  const modPage = await browser.newIsolatedPage(opts.baseUrl, opts.screenshotDir, { width: 390, height: 844 }, capturedHashes);
  const ownerPage = await browser.newIsolatedPage(opts.baseUrl, opts.screenshotDir, { width: 390, height: 844 }, capturedHashes);

  let t1Id = '';
  let t1Ver = 1;
  let tAppealId = '';
  let tAppealVer = 1;
  let opCaseId = '';
  let opCaseVer = 1;
  let opJitId = '';
  let opJitVer = 1;
  let reservationId = '';
  let planId = '';

  try {
    setStep('C01_RBAC_MEMBER');
    await memberPage.loginSyntheticApi('member');
    const memProj = await memberPage.browserContractCall(
      'CR-19.portal.projection.v1',
      { request_id: randId('req-mp'), scope: alphaScope, input: {} },
      { includeCsrf: false },
    );
    assert(
      memProj.status === 200
        && memProj.json?.result?.uid_active === true
        && memProj.json?.result?.own_profile === null
        && memProj.json?.result?.op_eligible === false
        && memProj.json?.result?.entitlements?.plan_tier === 'FREE',
      `C01 member projection mismatch: status=${memProj.status}`,
    );

    const hoursRes = await memberPage.browserContractCall(
      'CR-11.ticket.get_availability.v1',
      { request_id: randId('req-hrs'), scope: alphaScope, input: { community_id: 'comm-alpha' } },
      { includeCsrf: false },
    );
    assert(
      hoursRes.status === 200
        && hoursRes.json?.result?.available_now === true
        && hoursRes.json?.result?.community_id === 'comm-alpha'
        && Number(hoursRes.json?.result?.response_sla_minutes) > 0,
      `C01 get_availability failed: status=${hoursRes.status}`,
    );

    const memMyList = await memberPage.browserContractCall(
      'CR-11.ticket.list.v1',
      { request_id: randId('req-ml'), scope: alphaScope, input: { view: 'MY', community_id: 'comm-alpha' } },
      { includeCsrf: false },
    );
    assert(memMyList.status === 200 && Array.isArray(memMyList.json?.result?.tickets), `C01 member MY list failed: ${memMyList.status}`);

    const memQueueDeny = await memberPage.browserContractCall(
      'CR-11.ticket.list.v1',
      { request_id: randId('req-mq'), scope: alphaScope, input: { view: 'QUEUE', community_id: 'comm-alpha' } },
      { includeCsrf: false, expectError: true },
    );
    assert(memQueueDeny.status === 403, `C01 member QUEUE must be 403, got ${memQueueDeny.status}`);

    const memOpDeny = await memberPage.browserContractCall(
      'CR-14.op.case.open.v1',
      {
        request_id: randId('req-mop'),
        scope: alphaScope,
        input: { ticket_id: 'tkt-none', reason: 'test', target_resource_id: 'res-alpha-1', duration_seconds: 300 },
        idempotency_key: randId('idem-mop'),
        expected_version: 1,
      },
      { expectError: true },
    );
    assert(memOpDeny.status === 403, `C01 member OP case open must be 403, got ${memOpDeny.status}`);

    const memPlanDeny = await memberPage.browserContractCall(
      'CR-19.plan.change.v1',
      {
        request_id: randId('req-mpl'),
        scope: alphaScope,
        input: { target_plan: 'PRO', reason_code: 'MEMBER_ATTEMPT' },
        idempotency_key: randId('idem-mpl'),
        expected_version: 1,
      },
      { expectError: true },
    );
    assert(memPlanDeny.status === 403, `C01 member plan.change must be 403, got ${memPlanDeny.status}`);

    // Owner UI login & Support workspace check + regular owner denied OP lane
    setStep('C01_OWNER_SUPPORT_UI');
    await ownerPage.loginPersona('owner', 'home-owner');
    const ownerOpDeny = await ownerPage.browserContractCall(
      'CR-14.op.case.open.v1',
      {
        request_id: randId('req-oop'),
        scope: alphaScope,
        input: { ticket_id: 'tkt-none', reason: 'tenant owner attempt', target_resource_id: 'res-alpha-1', duration_seconds: 300 },
        idempotency_key: randId('idem-oop'),
        expected_version: 1,
      },
      { expectError: true },
    );
    assert(ownerOpDeny.status === 403, `C01 regular owner OP case open must be 403, got ${ownerOpDeny.status}`);

    await ownerPage.clickWhenEnabled('[data-testid="nav-support"]');
    await ownerPage.waitSupportSettled();
    await ownerPage.waitForSelector('[data-testid="support-hours-banner"]');
    await ownerPage.waitForSelector('[data-testid="support-nonclaim-banner"]');
    await ownerPage.evalJs(`window.scrollTo(0, 0)`);
    await sleep(120);
    await ownerPage.captureScreenshot('01_support_workspace.png', 320, 320);
    console.log('DEV36_CRITERION_01=PASS');

    // --------------------------------------------------------------------------
    // C02: Support Ticket Lifecycle + INTERNAL Visibility Isolation + CAS Reopen
    // --------------------------------------------------------------------------
    setStep('C02_TICKET_CREATE');
    const createRes = await memberPage.browserContractCall('CR-11.ticket.create.v1', {
      request_id: randId('req-tc'),
      scope: alphaScope,
      input: {
        community_id: 'comm-alpha',
        kind: 'GENERAL',
        subject_title: 'Notification delivery delay',
        body: 'Community alert notifications arrive several minutes late.',
      },
      idempotency_key: randId('idem-tc'),
      expected_version: 1,
    });
    assert(
      createRes.status === 200 && createRes.json?.result?.ticket?.state === 'OPEN',
      `C02 create ticket failed: ${createRes.status}`,
    );
    t1Id = createRes.json.result.ticket.ticket_id;
    t1Ver = Number(createRes.json.result.ticket.version);
    assert(t1Id.length > 0 && t1Ver === 1, `C02 invalid ticket id/ver: ${t1Id} v${t1Ver}`);

    // Member denied assign and INTERNAL reply
    setStep('C02_MEMBER_DENY');
    const memAssignDeny = await memberPage.browserContractCall(
      'CR-11.ticket.assign.v1',
      {
        request_id: randId('req-mad'),
        scope: alphaScope,
        input: { ticket_id: t1Id, assignee_id: 'subj-dev25-mod', reason_code: 'SELF_ASSIGN' },
        idempotency_key: randId('idem-mad'),
        expected_version: t1Ver,
      },
      { expectError: true },
    );
    assert(memAssignDeny.status === 403, `C02 member assign must be 403, got ${memAssignDeny.status}`);

    const memIntDeny = await memberPage.browserContractCall(
      'CR-11.ticket.reply.v1',
      {
        request_id: randId('req-mid'),
        scope: alphaScope,
        input: { ticket_id: t1Id, body: 'Member internal attempt', visibility: 'INTERNAL' },
        idempotency_key: randId('idem-mid'),
        expected_version: t1Ver,
      },
      { expectError: true },
    );
    assert(memIntDeny.status === 403, `C02 member INTERNAL reply must be 403, got ${memIntDeny.status}`);

    // Moderator logs in & triages ticket: list QUEUE -> assign -> PUBLIC reply -> INTERNAL reply
    setStep('C02_MOD_TRIAGE');
    await modPage.loginSyntheticApi('moderator');
    const modQueue = await modPage.browserContractCall(
      'CR-11.ticket.list.v1',
      { request_id: randId('req-mq2'), scope: alphaScope, input: { view: 'QUEUE', community_id: 'comm-alpha' } },
      { includeCsrf: false },
    );
    assert(
      modQueue.status === 200 && (modQueue.json?.result?.tickets || []).some((t) => t.ticket_id === t1Id),
      `C02 mod QUEUE missing ${t1Id}`,
    );

    const assignRes = await modPage.browserContractCall('CR-11.ticket.assign.v1', {
      request_id: randId('req-ta'),
      scope: alphaScope,
      input: { ticket_id: t1Id, assignee_id: 'subj-dev25-mod', reason_code: 'TRIAGE_ASSIGNED' },
      idempotency_key: randId('idem-ta'),
      expected_version: t1Ver,
    });
    assert(assignRes.status === 200 && assignRes.json?.result?.ticket?.state === 'ASSIGNED', `C02 assign failed: ${assignRes.status}`);
    t1Ver = Number(assignRes.json.result.ticket.version);

    const pubReply = await modPage.browserContractCall('CR-11.ticket.reply.v1', {
      request_id: randId('req-trp'),
      scope: alphaScope,
      input: { ticket_id: t1Id, body: 'We are investigating your delivery delay report.', visibility: 'PUBLIC' },
      idempotency_key: randId('idem-trp'),
      expected_version: t1Ver,
    });
    assert(pubReply.status === 200, `C02 PUBLIC reply failed: ${pubReply.status}`);
    t1Ver = Number(pubReply.json.result.ticket.version);

    const intReply = await modPage.browserContractCall('CR-11.ticket.reply.v1', {
      request_id: randId('req-tri'),
      scope: alphaScope,
      input: { ticket_id: t1Id, body: INTERNAL_NOTE_CANARY, visibility: 'INTERNAL' },
      idempotency_key: randId('idem-tri'),
      expected_version: t1Ver,
    });
    assert(intReply.status === 200, `C02 INTERNAL reply failed: ${intReply.status}`);
    t1Ver = Number(intReply.json.result.ticket.version);

    // Verify visibility isolation: team sees INTERNAL, member sees 0 INTERNAL
    setStep('C02_VISIBILITY_ISOL');
    const modRead = await modPage.browserContractCall(
      'CR-11.ticket.read.v1',
      { request_id: randId('req-mr'), scope: alphaScope, input: { ticket_id: t1Id } },
      { includeCsrf: false },
    );
    const modMsgs = modRead.json?.result?.ticket?.messages || [];
    assert(
      modRead.status === 200 && modMsgs.some((m) => m.visibility === 'INTERNAL' && m.body === INTERNAL_NOTE_CANARY),
      'C02 mod read missing INTERNAL message',
    );

    const memRead = await memberPage.browserContractCall(
      'CR-11.ticket.read.v1',
      { request_id: randId('req-mmr'), scope: alphaScope, input: { ticket_id: t1Id } },
      { includeCsrf: false },
    );
    const memMsgs = memRead.json?.result?.ticket?.messages || [];
    assert(
      memRead.status === 200
        && memMsgs.some((m) => m.visibility === 'PUBLIC')
        && !memMsgs.some((m) => m.visibility === 'INTERNAL')
        && !JSON.stringify(memRead.json).includes(INTERNAL_NOTE_CANARY),
      'C02 INTERNAL note leaked to non-team member read',
    );

    const memListCheck = await memberPage.browserContractCall(
      'CR-11.ticket.list.v1',
      { request_id: randId('req-mml'), scope: alphaScope, input: { view: 'MY', community_id: 'comm-alpha' } },
      { includeCsrf: false },
    );
    assert(
      memListCheck.status === 200 && !JSON.stringify(memListCheck.json).includes(INTERNAL_NOTE_CANARY),
      'C02 INTERNAL note leaked in member MY list',
    );

    // Escalate -> empty resolution close 400 -> valid close -> stale CAS reopen 409 -> valid reopen
    setStep('C02_ESC_CLOSE_REOPEN');
    const escRes = await modPage.browserContractCall('CR-11.ticket.escalate.v1', {
      request_id: randId('req-te'),
      scope: alphaScope,
      input: { ticket_id: t1Id, target_queue_id: 'L2_REVIEW', reason_code: 'NEEDS_L2_DIAGNOSTICS' },
      idempotency_key: randId('idem-te'),
      expected_version: t1Ver,
    });
    assert(escRes.status === 200 && escRes.json?.result?.ticket?.state === 'ESCALATED', `C02 escalate failed: ${escRes.status}`);
    t1Ver = Number(escRes.json.result.ticket.version);

    const badClose = await modPage.browserContractCall(
      'CR-11.ticket.close.v1',
      {
        request_id: randId('req-tcb'),
        scope: alphaScope,
        input: { ticket_id: t1Id, resolution_note: '   ' },
        idempotency_key: randId('idem-tcb'),
        expected_version: t1Ver,
      },
      { expectError: true },
    );
    assert(badClose.status === 400, `C02 empty resolution_note must be 400, got ${badClose.status}`);

    const closeRes = await modPage.browserContractCall('CR-11.ticket.close.v1', {
      request_id: randId('req-tcl'),
      scope: alphaScope,
      input: { ticket_id: t1Id, resolution_note: 'Bounded synthetic worker retry verified.' },
      idempotency_key: randId('idem-tcl'),
      expected_version: t1Ver,
    });
    assert(closeRes.status === 200 && closeRes.json?.result?.ticket?.state === 'CLOSED', `C02 close failed: ${closeRes.status}`);
    t1Ver = Number(closeRes.json.result.ticket.version);

    const staleReopen = await memberPage.browserContractCall(
      'CR-11.ticket.reopen.v1',
      {
        request_id: randId('req-trs'),
        scope: alphaScope,
        input: { ticket_id: t1Id, body: 'Stale reopen attempt' },
        idempotency_key: randId('idem-trs'),
        expected_version: 1,
      },
      { expectError: true },
    );
    assert(staleReopen.status === 409, `C02 stale CAS reopen must be 409, got ${staleReopen.status}`);

    const reopenRes = await memberPage.browserContractCall('CR-11.ticket.reopen.v1', {
      request_id: randId('req-tro'),
      scope: alphaScope,
      input: { ticket_id: t1Id, body: 'Delay reoccurred; please link diagnostics.' },
      idempotency_key: randId('idem-tro'),
      expected_version: t1Ver,
    });
    assert(reopenRes.status === 200 && reopenRes.json?.result?.ticket?.state === 'REOPENED', `C02 reopen failed: ${reopenRes.status}`);
    t1Ver = Number(reopenRes.json.result.ticket.version);

    // Owner UI refreshes and selects reopened ticket
    setStep('C02_UI_SCREENSHOT');
    await ownerPage.clickWhenEnabled('[data-testid="support-refresh-btn"]');
    await ownerPage.waitSupportSettled();
    await ownerPage.waitForSelector(`[data-testid="ticket-row-${t1Id}"]`, 12_000);
    await ownerPage.clickWhenEnabled(`[data-testid="ticket-row-${t1Id}"]`);
    await ownerPage.scrollBelowHeader(`[data-testid="ticket-row-${t1Id}"]`, { extraGap: 12 });
    await ownerPage.captureScreenshot('02_support_lifecycle.png', 320, 320);
    console.log('DEV36_CRITERION_02=PASS');

    // --------------------------------------------------------------------------
    // C03: Appeal Submission & Measure-Isolated Review
    // --------------------------------------------------------------------------
    setStep('C03_APPEAL_SUBMIT');
    const badAppeal = await memberPage.browserContractCall(
      'CR-11.ticket.create.v1',
      {
        request_id: randId('req-ab'),
        scope: alphaScope,
        input: {
          community_id: 'comm-alpha',
          kind: 'APPEAL',
          subject_title: 'Missing restriction id appeal',
          body: 'Should fail validation without restriction_id.',
        },
        idempotency_key: randId('idem-ab'),
        expected_version: 1,
      },
      { expectError: true },
    );
    assert(badAppeal.status === 400, `C03 APPEAL without restriction_id must be 400, got ${badAppeal.status}`);

    const appealCreate = await memberPage.browserContractCall('CR-11.ticket.create.v1', {
      request_id: randId('req-ac'),
      scope: alphaScope,
      input: {
        community_id: 'comm-alpha',
        kind: 'APPEAL',
        subject_title: 'Appeal temporary flood mute',
        body: 'Requesting review of restr-appeal-1 mute restriction.',
        restriction_id: 'restr-appeal-1',
      },
      idempotency_key: randId('idem-ac'),
      expected_version: 1,
    });
    assert(
      appealCreate.status === 200
        && appealCreate.json?.result?.ticket?.kind === 'APPEAL'
        && appealCreate.json?.result?.ticket?.restriction_id === 'restr-appeal-1',
      `C03 appeal create failed: ${appealCreate.status}`,
    );
    tAppealId = appealCreate.json.result.ticket.ticket_id;
    tAppealVer = Number(appealCreate.json.result.ticket.version);

    setStep('C03_APPEAL_REVIEW');
    const reviewRes = await modPage.browserContractCall('CR-11.appeal.review.v1', {
      request_id: randId('req-ar'),
      scope: alphaScope,
      input: {
        ticket_id: tAppealId,
        decision: 'OVERTURN',
        reason_code: 'FALSE_POSITIVE_VERIFIED',
      },
      idempotency_key: randId('idem-ar'),
      expected_version: tAppealVer,
    });
    assert(
      reviewRes.status === 200 && reviewRes.json?.result?.restriction?.status === 'OVERTURNED',
      `C03 appeal review failed: ${reviewRes.status}`,
    );

    // Measure isolation: restr-appeal-1 == OVERTURNED, sibling restr-sibling-2 == ACTIVE
    setStep('C03_MEASURE_ISOL');
    const postAppealProj = await modPage.browserContractCall(
      'CR-19.portal.projection.v1',
      { request_id: randId('req-pap'), scope: alphaScope, input: {} },
      { includeCsrf: false },
    );
    const restrs = postAppealProj.json?.result?.appealable_restrictions || [];
    const rAppeal = restrs.find((r) => r.restriction_id === 'restr-appeal-1');
    const rSibling = restrs.find((r) => r.restriction_id === 'restr-sibling-2');
    assert(rAppeal?.status === 'OVERTURNED', `C03 restr-appeal-1 not OVERTURNED: ${rAppeal?.status}`);
    assert(rSibling?.status === 'ACTIVE', `C03 sibling restr-sibling-2 mutated: ${rSibling?.status}`);

    await ownerPage.clickWhenEnabled('[data-testid="support-refresh-btn"]');
    await ownerPage.waitSupportSettled();
    await ownerPage.waitForSelector(`[data-testid="ticket-row-${tAppealId}"]`, 12_000);
    await ownerPage.clickWhenEnabled(`[data-testid="ticket-row-${tAppealId}"]`);
    await ownerPage.scrollBelowHeader(`[data-testid="ticket-row-${tAppealId}"]`, { extraGap: 12 });
    await ownerPage.captureScreenshot('03_support_appeal.png', 320, 320);
    console.log('DEV36_CRITERION_03=PASS');

    // --------------------------------------------------------------------------
    // C04: Diagnostic Link + OP Case + Independent Two-Person JIT + Redacted Read
    // --------------------------------------------------------------------------
    setStep('C04_DIAG_LINK');
    const linkRes = await ownerPage.browserContractCall('CR-11.ticket.link_diagnostic.v1', {
      request_id: randId('req-ld'),
      scope: alphaScope,
      input: { ticket_id: t1Id, operation_id: 'op-diag-alpha-1' },
      idempotency_key: randId('idem-ld'),
      expected_version: t1Ver,
    });
    assert(
      linkRes.status === 200 && linkRes.json?.result?.diagnostic_ref?.visibility === 'OP_REDACTED',
      `C04 link_diagnostic failed: ${linkRes.status}`,
    );
    t1Ver = Number(linkRes.json.result.ticket.version);

    const memDiagRead = await memberPage.browserContractCall(
      'CR-11.ticket.read.v1',
      { request_id: randId('req-mdr'), scope: alphaScope, input: { ticket_id: t1Id } },
      { includeCsrf: false },
    );
    const linkedList = memDiagRead.json?.result?.ticket?.linked_diagnostics || [];
    assert(
      memDiagRead.status === 200 && linkedList.some((d) => d.operation_id === 'op-diag-alpha-1' && d.visibility === 'OP_REDACTED'),
      'C04 member read missing OP_REDACTED diagnostic link',
    );

    // OP Actor #1 (`privacy_agent`) opens OP case, requests JIT, and fails self-approval (403)
    setStep('C04_OP_CASE_JIT_REQ');
    const privacyPage = await browser.newIsolatedPage(opts.baseUrl, opts.screenshotDir, { width: 390, height: 844 }, capturedHashes);
    try {
      await privacyPage.loginSyntheticApi('privacy_agent');
      const openCaseRes = await privacyPage.browserContractCall('CR-14.op.case.open.v1', {
        request_id: randId('req-oc'),
        scope: alphaScope,
        input: {
          ticket_id: t1Id,
          reason: 'Bounded OP redacted diagnostics inspection for delayed alerts',
          target_resource_id: 'res-alpha-1',
          duration_seconds: 600,
        },
        idempotency_key: randId('idem-oc'),
        expected_version: 1,
      });
      assert(openCaseRes.status === 200 && Boolean(openCaseRes.json?.result?.case_id), `C04 op.case.open failed: ${openCaseRes.status}`);
      opCaseId = openCaseRes.json.result.case_id;
      opCaseVer = Number(openCaseRes.json.result.case?.version || 1);

      const reqJitRes = await privacyPage.browserContractCall('CR-14.op.jit.request.v1', {
        request_id: randId('req-jr'),
        scope: alphaScope,
        input: {
          case_id: opCaseId,
          expected_case_version: opCaseVer,
          actions: ['diagnostics.read'],
          duration_seconds: 600,
        },
        idempotency_key: randId('idem-jr'),
        expected_version: opCaseVer,
      });
      assert(
        reqJitRes.status === 200 && reqJitRes.json?.result?.jit_grant?.state === 'PENDING',
        `C04 op.jit.request failed: ${reqJitRes.status}`,
      );
      opJitId = reqJitRes.json.result.jit_grant.jit_id;
      opJitVer = Number(reqJitRes.json.result.jit_grant.version || 1);

      // Fail-closed self-approval check
      setStep('C04_SELF_APPROVE_403');
      const selfApprove = await privacyPage.browserContractCall(
        'CR-14.op.jit.decide.v1',
        {
          request_id: randId('req-jsa'),
          scope: alphaScope,
          input: { jit_id: opJitId, expected_version: opJitVer, decision: 'APPROVE', reason: 'Self approve attempt' },
          idempotency_key: randId('idem-jsa'),
          expected_version: opJitVer,
        },
        { expectError: true },
      );
      const selfErrCode = selfApprove.json?.code || selfApprove.json?.error?.code || '';
      assert(
        selfApprove.status === 403 && selfErrCode === 'SELF_APPROVAL_FORBIDDEN',
        `C04 self-approval must be 403 SELF_APPROVAL_FORBIDDEN, got ${selfApprove.status} ${selfErrCode}`,
      );
    } finally {
      await privacyPage.close();
    }

    // Independent OP Actor #2 (`owner_with_diag`) approves JIT, reads redacted diagnostics in UI, tests expiry & revoke
    setStep('C04_OP_INDEP_APPROVE');
    const opDiagPage = await browser.newIsolatedPage(opts.baseUrl, opts.screenshotDir, { width: 390, height: 844 }, capturedHashes);
    try {
      await opDiagPage.loginPersona('owner_with_diag', 'home-owner');
      await opDiagPage.clickWhenEnabled('[data-testid="nav-support"]');
      await opDiagPage.waitSupportSettled();

      const approveRes = await opDiagPage.browserContractCall('CR-14.op.jit.decide.v1', {
        request_id: randId('req-ja'),
        scope: alphaScope,
        input: { jit_id: opJitId, expected_version: opJitVer, decision: 'APPROVE', reason: 'Independent OP authorization' },
        idempotency_key: randId('idem-ja'),
        expected_version: opJitVer,
      });
      assert(
        approveRes.status === 200 && approveRes.json?.result?.jit_grant?.state === 'ACTIVE',
        `C04 independent JIT approve failed: ${approveRes.status}`,
      );
      opJitVer = Number(approveRes.json.result.jit_grant.version);

      // Regular tenant owner & member still denied diagnostics.read (403 OP_LANE_REQUIRED)
      const ownerDiagDeny = await ownerPage.browserContractCall(
        'CR-10.op.case.diagnostics.read.v1',
        {
          request_id: randId('req-odd'),
          scope: alphaScope,
          input: { operator_case_id: opCaseId, jit_grant_id: opJitId, operation_id: 'op-diag-alpha-1' },
        },
        { includeCsrf: false, expectError: true },
      );
      assert(ownerDiagDeny.status === 403, `C04 regular owner diagnostics.read must be 403, got ${ownerDiagDeny.status}`);

      const memDiagDeny = await memberPage.browserContractCall(
        'CR-10.op.case.diagnostics.read.v1',
        {
          request_id: randId('req-mdd'),
          scope: alphaScope,
          input: { operator_case_id: opCaseId, jit_grant_id: opJitId, operation_id: 'op-diag-alpha-1' },
        },
        { includeCsrf: false, expectError: true },
      );
      assert(memDiagDeny.status === 403, `C04 member diagnostics.read must be 403, got ${memDiagDeny.status}`);

      // Verify redacted diagnostics read via API + expired JIT fail-closed + UI button click
      setStep('C04_OP_DIAG_READ');
      const diagApi = await opDiagPage.browserContractCall(
        'CR-10.op.case.diagnostics.read.v1',
        {
          request_id: randId('req-dr'),
          scope: alphaScope,
          input: { operator_case_id: opCaseId, jit_grant_id: opJitId, operation_id: 'op-diag-alpha-1' },
        },
        { includeCsrf: false },
      );
      assert(
        diagApi.status === 200
          && diagApi.json?.result?.tenant_redacted === true
          && diagApi.json?.result?.secrets_stripped === true
          && Array.isArray(diagApi.json?.result?.reason_codes)
          && diagApi.json.result.reason_codes.length >= 1,
        `C04 diagnostics.read failed: ${diagApi.status}`,
      );

      const expiredDiag = await opDiagPage.browserContractCall(
        'CR-10.op.case.diagnostics.read.v1',
        {
          request_id: randId('req-dre'),
          scope: alphaScope,
          input: {
            operator_case_id: opCaseId,
            jit_grant_id: opJitId,
            operation_id: 'op-diag-alpha-1',
            now_secs: Math.floor(Date.now() / 1000) + 7200,
          },
        },
        { includeCsrf: false, expectError: true },
      );
      assert(expiredDiag.status === 403, `C04 expired JIT must be 403, got ${expiredDiag.status}`);

      await opDiagPage.clickWhenEnabled('[data-testid="support-refresh-btn"]');
      await opDiagPage.waitSupportSettled();
      await opDiagPage.clickWhenEnabled('[data-testid="op-diag-read-btn"]');
      await opDiagPage.waitForCondition(
        `(document.querySelector('[data-testid="op-diag-output"]')?.innerText || '').includes('op-diag-alpha-1')`,
        'op-diag-output rendered',
        12_000,
      );
      await opDiagPage.scrollBelowHeader('[data-testid="support-op-panel"]', { extraGap: 10 });
      await opDiagPage.captureScreenshot('04_op_case_diagnostics.png', 320, 320);

      // Revoke JIT & verify subsequent read fails closed (403)
      setStep('C04_OP_JIT_REVOKE');
      const revokeRes = await opDiagPage.browserContractCall('CR-14.op.jit.revoke.v1', {
        request_id: randId('req-jrv'),
        scope: alphaScope,
        input: { jit_id: opJitId, expected_version: opJitVer, close_case: true, reason: 'Redacted inspection completed' },
        idempotency_key: randId('idem-jrv'),
        expected_version: opJitVer,
      });
      assert(
        revokeRes.status === 200
          && revokeRes.json?.result?.jit_grant?.state === 'REVOKED'
          && revokeRes.json?.result?.case_closed === true,
        `C04 op.jit.revoke failed: ${revokeRes.status}`,
      );

      const postRevokeRead = await opDiagPage.browserContractCall(
        'CR-10.op.case.diagnostics.read.v1',
        {
          request_id: randId('req-prr'),
          scope: alphaScope,
          input: { operator_case_id: opCaseId, jit_grant_id: opJitId, operation_id: 'op-diag-alpha-1' },
        },
        { includeCsrf: false, expectError: true },
      );
      assert(postRevokeRead.status === 403, `C04 post-revoke read must be 403, got ${postRevokeRead.status}`);

      await opDiagPage.assertCleanRuntime('C04_OP_DIAG');
      await opDiagPage.assertNoSecretLeaks('C04_OP_DIAG');
    } finally {
      await opDiagPage.close();
    }
    console.log('DEV36_CRITERION_04=PASS');

    // --------------------------------------------------------------------------
    // C05: Voluntary Profile Lifecycle, UID Separation & Field Minimization
    // --------------------------------------------------------------------------
    setStep('C05_PROFILE_PRECHECK');
    await ownerPage.clickWhenEnabled('[data-testid="nav-profile"]');
    await ownerPage.waitProfileSettled();
    await ownerPage.waitForSelector('[data-testid="profile-uid-badge"]');

    const preRead = await ownerPage.browserContractCall(
      'CR-15.profile.read.v1',
      { request_id: randId('req-pr0'), scope: alphaScope, input: {} },
      { includeCsrf: false },
    );
    assert(
      preRead.status === 200 && preRead.json?.result?.own_profile === null && preRead.json?.result?.uid_active === true,
      `C05 pre-create profile.read mismatch: ${preRead.status}`,
    );

    const optOutCreate = await ownerPage.browserContractCall(
      'CR-15.profile.create.v1',
      {
        request_id: randId('req-pc0'),
        scope: alphaScope,
        input: { notice_version: 'v1', opt_in: false, display_name: 'Should Fail' },
        idempotency_key: randId('idem-pc0'),
        expected_version: 1,
      },
      { expectError: true },
    );
    assert(optOutCreate.status === 400, `C05 opt_in=false must be 400, got ${optOutCreate.status}`);

    // Create voluntary profile via UI
    setStep('C05_PROFILE_CREATE');
    await ownerPage.fillTextField('[data-testid="profile-name-input"]', 'Alpha Community Lead');
    await ownerPage.fillTextField('[data-testid="profile-bio-input"]', 'Steward of Alpha privacy controls');
    await ownerPage.clickWhenEnabled('[data-testid="profile-create-btn"]');
    await ownerPage.waitForCondition(
      `(() => { const b = document.querySelector('[data-testid="profile-save-btn"]'); return Boolean(b && !b.disabled); })()`,
      'profile-save-btn enabled after create',
      12_000,
    );

    const afterCreate = await ownerPage.browserContractCall(
      'CR-15.profile.read.v1',
      { request_id: randId('req-pr1'), scope: alphaScope, input: {} },
      { includeCsrf: false },
    );
    const prof = afterCreate.json?.result?.own_profile;
    assert(
      afterCreate.status === 200
        && Boolean(prof?.profile_id)
        && prof.visibility === 'PRIVATE'
        && Array.isArray(prof.published_fields)
        && prof.published_fields.length === 0,
      `C05 newly created profile must be PRIVATE with []: vis=${prof?.visibility}`,
    );
    const profileId = prof.profile_id;
    let profileVer = Number(prof.version);

    // Stale CAS 409 on update -> valid update -> publish COMMUNITY (display_name only)
    setStep('C05_PROFILE_PUB_LOOK');
    const staleProfUpd = await ownerPage.browserContractCall(
      'CR-15.profile.update.v1',
      {
        request_id: randId('req-pus'),
        scope: alphaScope,
        input: { bio: 'Stale bio' },
        idempotency_key: randId('idem-pus'),
        expected_version: 999,
      },
      { expectError: true },
    );
    assert(staleProfUpd.status === 409, `C05 stale profile update must be 409, got ${staleProfUpd.status}`);

    const profUpd = await ownerPage.browserContractCall('CR-15.profile.update.v1', {
      request_id: randId('req-pu'),
      scope: alphaScope,
      input: { display_name: 'Alpha Community Lead', bio: 'Private bio never published' },
      idempotency_key: randId('idem-pu'),
      expected_version: profileVer,
    });
    assert(profUpd.status === 200, `C05 profile update failed: ${profUpd.status}`);
    profileVer = Number(profUpd.json.result.profile.version);

    const profPub = await ownerPage.browserContractCall('CR-15.profile.publish.v1', {
      request_id: randId('req-pp'),
      scope: alphaScope,
      input: { published_fields: ['display_name'], visibility: 'COMMUNITY' },
      idempotency_key: randId('idem-pp'),
      expected_version: profileVer,
    });
    assert(profPub.status === 200 && profPub.json?.result?.profile?.visibility === 'COMMUNITY', `C05 publish failed: ${profPub.status}`);
    profileVer = Number(profPub.json.result.profile.version);

    const commLookup = await ownerPage.browserContractCall(
      'CR-15.profile.lookup.v1',
      {
        request_id: randId('req-plc'),
        scope: alphaScope,
        input: { profile_id: profileId, caller_audience: 'COMMUNITY' },
      },
      { includeCsrf: false },
    );
    assert(
      commLookup.status === 200
        && commLookup.json?.result?.fields?.display_name === 'Alpha Community Lead'
        && commLookup.json?.result?.fields?.bio === undefined,
      `C05 COMMUNITY lookup must minimize to display_name only: ${JSON.stringify(commLookup.json?.result?.fields)}`,
    );

    const pubLookupDeny = await ownerPage.browserContractCall(
      'CR-15.profile.lookup.v1',
      {
        request_id: randId('req-plp'),
        scope: alphaScope,
        input: { profile_id: profileId, caller_audience: 'PUBLIC' },
      },
      { includeCsrf: false, expectError: true },
    );
    assert(pubLookupDeny.status === 403 || pubLookupDeny.status === 404, `C05 PUBLIC lookup on COMMUNITY must be 403/404, got ${pubLookupDeny.status}`);

    // Withdraw != delete
    setStep('C05_PROFILE_WITHDRAW');
    const withdrawRes = await ownerPage.browserContractCall('CR-15.profile.unpublish.v1', {
      request_id: randId('req-pw'),
      scope: alphaScope,
      input: { reason_code: 'USER_WITHDRAW' },
      idempotency_key: randId('idem-pw'),
      expected_version: profileVer,
    });
    assert(withdrawRes.status === 200 && withdrawRes.json?.result?.profile?.visibility === 'PRIVATE', `C05 withdraw failed: ${withdrawRes.status}`);
    profileVer = Number(withdrawRes.json.result.profile.version);

    const afterWithdrawLookup = await ownerPage.browserContractCall(
      'CR-15.profile.lookup.v1',
      {
        request_id: randId('req-plw'),
        scope: alphaScope,
        input: { profile_id: profileId, caller_audience: 'COMMUNITY' },
      },
      { includeCsrf: false, expectError: true },
    );
    assert(afterWithdrawLookup.status === 404, `C05 post-withdraw lookup must be 404, got ${afterWithdrawLookup.status}`);

    const afterWithdrawRead = await ownerPage.browserContractCall(
      'CR-15.profile.read.v1',
      { request_id: randId('req-prw'), scope: alphaScope, input: {} },
      { includeCsrf: false },
    );
    assert(
      afterWithdrawRead.status === 200
        && afterWithdrawRead.json?.result?.own_profile?.profile_id === profileId
        && afterWithdrawRead.json?.result?.uid_active === true,
      'C05 withdraw must preserve private profile and active UID',
    );

    await ownerPage.clickWhenEnabled('[data-testid="profile-refresh-btn"]');
    await ownerPage.waitProfileSettled();
    await ownerPage.scrollBelowHeader('[data-testid="profile-privacy-panel"]', { extraGap: 10 });
    await ownerPage.captureScreenshot('05_profile_privacy.png', 320, 320);

    // Delete voluntary profile -> UID remains active, delete watermark & cache ack advance
    setStep('C05_PROFILE_DELETE');
    const deleteRes = await ownerPage.browserContractCall('CR-15.profile.delete.v1', {
      request_id: randId('req-pd'),
      scope: alphaScope,
      input: { reason_code: 'USER_REQUESTED_DELETE', confirmation_ref: 'confirm-delete-owner' },
      idempotency_key: randId('idem-pd'),
      expected_version: profileVer,
    });
    assert(
      deleteRes.status === 200
        && deleteRes.json?.result?.deleted === true
        && deleteRes.json?.result?.uid_active === true
        && Number(deleteRes.json?.result?.deleted_watermark || 0) >= 1
        && Number(deleteRes.json?.result?.cache_ack_generation || 0) >= 1,
      `C05 profile delete failed: ${deleteRes.status}`,
    );

    const postDelLookup = await ownerPage.browserContractCall(
      'CR-15.profile.lookup.v1',
      {
        request_id: randId('req-pld'),
        scope: alphaScope,
        input: { profile_id: profileId, caller_audience: 'COMMUNITY' },
      },
      { includeCsrf: false, expectError: true },
    );
    assert(postDelLookup.status === 404, `C05 post-delete lookup must be 404, got ${postDelLookup.status}`);

    const postDelProj = await ownerPage.browserContractCall(
      'CR-19.portal.projection.v1',
      { request_id: randId('req-pdp'), scope: alphaScope, input: {} },
      { includeCsrf: false },
    );
    assert(
      postDelProj.status === 200 && postDelProj.json?.result?.uid_active === true && postDelProj.json?.result?.own_profile === null,
      'C05 operational UID must remain active after profile delete',
    );
    console.log('DEV36_CRITERION_05=PASS');

    // --------------------------------------------------------------------------
    // C06: Global Handle Registry, Quarantine & Step-Up Reissue Generation
    // --------------------------------------------------------------------------
    setStep('C06_HANDLE_AVAIL');
    await ownerPage.clickWhenEnabled('[data-testid="profile-refresh-btn"]');
    await ownerPage.waitProfileSettled();
    await ownerPage.fillTextField('[data-testid="handle-query-input"]', '@Nova_Handle');
    await ownerPage.clickWhenEnabled('[data-testid="handle-check-btn"]');
    await ownerPage.waitForCondition(
      `(document.querySelector('[data-testid="handle-availability-badge"]')?.innerText || '').includes('nova_handle')`,
      'handle-availability-badge updated',
      12_000,
    );

    const availApi = await ownerPage.browserContractCall(
      'CR-16.handle.availability.v1',
      { request_id: randId('req-ha'), scope: alphaScope, input: { handle: '@Nova_Handle' } },
      { includeCsrf: false },
    );
    assert(
      availApi.status === 200
        && availApi.json?.result?.normalized_handle === 'nova_handle'
        && availApi.json?.result?.available === true
        && availApi.json?.result?.status_code === 'AVAILABLE'
        && !Object.prototype.hasOwnProperty.call(availApi.json.result, 'owner_subject_id')
        && !Object.prototype.hasOwnProperty.call(availApi.json.result, 'tenant_id'),
      `C06 availability check failed or leaked owner: ${JSON.stringify(availApi.json?.result)}`,
    );

    // Claim via UI -> gen #1 CLAIMED
    setStep('C06_HANDLE_CLAIM');
    await ownerPage.clickWhenEnabled('[data-testid="handle-claim-btn"]');
    await ownerPage.waitForCondition(
      `(() => { const t = document.querySelector('[data-testid="handle-generation-badge"]')?.innerText || ''; return t.includes('#1') && t.includes('CLAIMED'); })()`,
      'handle claimed gen #1',
      12_000,
    );

    const projAfterClaim = await ownerPage.browserContractCall(
      'CR-19.portal.projection.v1',
      { request_id: randId('req-phc'), scope: alphaScope, input: {} },
      { includeCsrf: false },
    );
    const hRec1 = (projAfterClaim.json?.result?.handle_records || []).find((h) => h.normalized_handle === 'nova_handle');
    assert(
      Boolean(hRec1?.reservation_id) && Number(hRec1.generation) === 1 && hRec1.state === 'CLAIMED',
      `C06 handle record mismatch after claim: ${JSON.stringify(hRec1)}`,
    );
    reservationId = hRec1.reservation_id;
    const linkToken1 = hRec1.handle_link_token;

    // Duplicate claim -> 409 HANDLE_ALREADY_CLAIMED; owner-blind availability -> CLAIMED
    const dupClaim = await ownerPage.browserContractCall(
      'CR-16.handle.claim.v1',
      {
        request_id: randId('req-hdc'),
        scope: alphaScope,
        input: { handle: 'nova_handle' },
        idempotency_key: randId('idem-hdc'),
        expected_version: 1,
      },
      { expectError: true },
    );
    assert(dupClaim.status === 409, `C06 duplicate claim must be 409, got ${dupClaim.status}`);

    const availClaimed = await ownerPage.browserContractCall(
      'CR-16.handle.availability.v1',
      { request_id: randId('req-hac'), scope: alphaScope, input: { handle: 'nova_handle' } },
      { includeCsrf: false },
    );
    assert(
      availClaimed.status === 200
        && availClaimed.json?.result?.available === false
        && availClaimed.json?.result?.status_code === 'CLAIMED'
        && !Object.prototype.hasOwnProperty.call(availClaimed.json.result, 'owner_subject_id'),
      'C06 claimed availability check failed or leaked owner',
    );

    // Release via UI -> QUARANTINED; naive reclaim -> 409; missing Step-Up reissue -> 403
    setStep('C06_HANDLE_RELEASE');
    await ownerPage.clickWhenEnabled('[data-testid="handle-release-btn"]');
    await ownerPage.waitForCondition(
      `(document.querySelector('[data-testid="handle-generation-badge"]')?.innerText || '').includes('QUARANTINED')`,
      'handle quarantined after release',
      12_000,
    );

    const naiveReclaim = await ownerPage.browserContractCall(
      'CR-16.handle.claim.v1',
      {
        request_id: randId('req-hnr'),
        scope: alphaScope,
        input: { handle: 'nova_handle' },
        idempotency_key: randId('idem-hnr'),
        expected_version: 1,
      },
      { expectError: true },
    );
    assert(naiveReclaim.status === 409, `C06 quarantined reclaim must be 409, got ${naiveReclaim.status}`);

    const projQuar = await ownerPage.browserContractCall(
      'CR-19.portal.projection.v1',
      { request_id: randId('req-phq'), scope: alphaScope, input: {} },
      { includeCsrf: false },
    );
    const hRecQuar = (projQuar.json?.result?.handle_records || []).find((h) => h.normalized_handle === 'nova_handle');
    assert(hRecQuar?.state === 'QUARANTINED', 'C06 expected QUARANTINED handle');

    const noStepUpReissue = await ownerPage.browserContractCall(
      'CR-16.handle.reissue.review.v1',
      {
        request_id: randId('req-hns'),
        scope: alphaScope,
        input: { reservation_id: reservationId, generation: 1, decision: 'APPROVE', reason_code: 'NO_STEPUP' },
        idempotency_key: randId('idem-hns'),
        expected_version: Number(hRecQuar.version),
      },
      { expectError: true },
    );
    assert(noStepUpReissue.status === 403, `C06 reissue without Step-Up must be 403, got ${noStepUpReissue.status}`);

    // Approve reissue via UI Step-Up -> gen #2 AVAILABLE -> Reclaim via UI -> gen #2 CLAIMED
    setStep('C06_HANDLE_REISSUE');
    await ownerPage.clickWhenEnabled('[data-testid="handle-reissue-stepup-btn"]');
    await ownerPage.clickWhenEnabled('[data-testid="handle-reissue-approve-btn"]');
    await ownerPage.waitForCondition(
      `(() => { const t = document.querySelector('[data-testid="handle-generation-badge"]')?.innerText || ''; return t.includes('#2') && t.includes('AVAILABLE'); })()`,
      'handle reissued gen #2 AVAILABLE',
      15_000,
    );

    await ownerPage.clickWhenEnabled('[data-testid="handle-claim-btn"]');
    await ownerPage.waitForCondition(
      `(() => { const t = document.querySelector('[data-testid="handle-generation-badge"]')?.innerText || ''; return t.includes('#2') && t.includes('CLAIMED'); })()`,
      'handle reclaimed gen #2 CLAIMED',
      12_000,
    );

    const projReclaimed = await ownerPage.browserContractCall(
      'CR-19.portal.projection.v1',
      { request_id: randId('req-phr'), scope: alphaScope, input: {} },
      { includeCsrf: false },
    );
    const hRec2 = (projReclaimed.json?.result?.handle_records || []).find((h) => h.normalized_handle === 'nova_handle');
    assert(
      Number(hRec2?.generation) === 2
        && hRec2?.state === 'CLAIMED'
        && hRec2?.handle_link_token !== linkToken1,
      `C06 reclaimed handle gen/token mismatch: ${JSON.stringify(hRec2)}`,
    );

    // Stale generation=1 release fails closed with 409 STALE_HANDLE_GENERATION
    const staleGenRel = await ownerPage.browserContractCall(
      'CR-16.handle.release.v1',
      {
        request_id: randId('req-hsr'),
        scope: alphaScope,
        input: { handle: 'nova_handle', generation: 1 },
        idempotency_key: randId('idem-hsr'),
        expected_version: Number(hRec2.version),
      },
      { expectError: true },
    );
    assert(staleGenRel.status === 409, `C06 stale generation release must be 409, got ${staleGenRel.status}`);

    await ownerPage.scrollBelowHeader('[data-testid="handle-registry-panel"]', { extraGap: 10 });
    await ownerPage.captureScreenshot('06_handle_registry.png', 320, 320);
    console.log('DEV36_CRITERION_06=PASS');

    // --------------------------------------------------------------------------
    // C07 Part 1: Freemium Plans, Quotas, Step-Up Transitions & Downgrade Preserve
    // --------------------------------------------------------------------------
    setStep('C07_PLANS_ENTITLE');
    await ownerPage.clickWhenEnabled('[data-testid="nav-plans"]');
    await ownerPage.waitPlansSettled();
    await ownerPage.waitForSelector('[data-testid="plans-nonadmin-notice"]');
    await ownerPage.waitForSelector('[data-testid="plans-nobilling-notice"]');

    const entInit = await ownerPage.browserContractCall(
      'CR-03.entitlements.read.v1',
      { request_id: randId('req-er0'), scope: alphaScope, input: {} },
      { includeCsrf: false },
    );
    const e0 = entInit.json?.result;
    assert(
      entInit.status === 200
        && e0?.plan_tier === 'FREE'
        && e0?.entitlement_grants_admin_rights === false
        && e0?.billing_payments_enabled === false
        && e0?.downgrade_preserved_data === true,
      `C07 initial entitlements mismatch: ${JSON.stringify(e0)}`,
    );
    planId = e0.plan_id;
    let planVer = Number(e0.version);

    // Quota overflow probe on FREE (limit=2) -> 403 QUOTA_EXCEEDED
    setStep('C07_PLANS_QUOTA');
    const freeOverflow = await ownerPage.browserContractCall(
      'CR-19.plan.quota.check.v1',
      {
        request_id: randId('req-qo1'),
        scope: alphaScope,
        input: { quota_kind: 'rules', delta: 3, consume: false },
      },
      { expectError: true },
    );
    assert(freeOverflow.status === 403, `C07 FREE quota overflow must be 403, got ${freeOverflow.status}`);

    const freeConsume = await ownerPage.browserContractCall('CR-19.plan.quota.check.v1', {
      request_id: randId('req-qc1'),
      scope: alphaScope,
      input: { quota_kind: 'rules', delta: 2, consume: true },
      idempotency_key: randId('idem-qc1'),
      expected_version: planVer,
    });
    assert(
      freeConsume.status === 200 && freeConsume.json?.result?.used === 2 && freeConsume.json?.result?.remaining === 0,
      `C07 FREE consume 2 failed: ${freeConsume.status}`,
    );
    planVer = Number(freeConsume.json.result.version);

    const freeConsumeOver = await ownerPage.browserContractCall(
      'CR-19.plan.quota.check.v1',
      {
        request_id: randId('req-qo2'),
        scope: alphaScope,
        input: { quota_kind: 'rules', delta: 1, consume: true },
        idempotency_key: randId('idem-qo2'),
        expected_version: planVer,
      },
      { expectError: true },
    );
    assert(freeConsumeOver.status === 403, `C07 FREE consume over limit must be 403, got ${freeConsumeOver.status}`);

    // Missing Step-Up on plan.change -> 403
    setStep('C07_PLAN_UPGRADE');
    const noStepUpPlan = await ownerPage.browserContractCall(
      'CR-19.plan.change.v1',
      {
        request_id: randId('req-pns'),
        scope: alphaScope,
        input: { target_plan: 'PRO', reason_code: 'NO_STEPUP' },
        idempotency_key: randId('idem-pns'),
        expected_version: planVer,
      },
      { expectError: true },
    );
    assert(noStepUpPlan.status === 403, `C07 plan.change without Step-Up must be 403, got ${noStepUpPlan.status}`);

    // Mint Step-Up proof -> FREE -> PRO; replay consumed proof -> 409/403
    const proProofId = await ownerPage.mintStepUpProof('proj-alpha', 'CR-19.plan.change.v1', planId);
    const upgradeRes = await ownerPage.browserContractCall('CR-19.plan.change.v1', {
      request_id: randId('req-pup'),
      scope: alphaScope,
      input: { target_plan: 'PRO', reason_code: 'UPGRADE_FOR_RULES' },
      idempotency_key: randId('idem-pup'),
      expected_version: planVer,
      security_references: { proof_id: proProofId },
    });
    assert(
      upgradeRes.status === 200
        && upgradeRes.json?.result?.plan_tier === 'PRO'
        && upgradeRes.json?.result?.entitlement_grants_admin_rights === false
        && upgradeRes.json?.result?.billing_payments_enabled === false,
      `C07 upgrade FREE->PRO failed: ${upgradeRes.status}`,
    );
    planVer = Number(upgradeRes.json.result.version);

    const replayProofRes = await ownerPage.browserContractCall(
      'CR-19.plan.change.v1',
      {
        request_id: randId('req-prp'),
        scope: alphaScope,
        input: { target_plan: 'ENTERPRISE', reason_code: 'REPLAY_PROOF' },
        idempotency_key: randId('idem-prp'),
        expected_version: planVer,
        security_references: { proof_id: proProofId },
      },
      { expectError: true },
    );
    assert(
      replayProofRes.status === 409 || replayProofRes.status === 403,
      `C07 consumed Step-Up proof replay must fail closed 409/403, got ${replayProofRes.status}`,
    );

    // Consume 3 more rules on PRO -> rules_used = 5
    const proConsume = await ownerPage.browserContractCall('CR-19.plan.quota.check.v1', {
      request_id: randId('req-qc2'),
      scope: alphaScope,
      input: { quota_kind: 'rules', delta: 3, consume: true },
      idempotency_key: randId('idem-qc2'),
      expected_version: planVer,
    });
    assert(
      proConsume.status === 200 && proConsume.json?.result?.used === 5 && proConsume.json?.result?.limit === 20,
      `C07 PRO consume 3 failed: ${proConsume.status}`,
    );
    planVer = Number(proConsume.json.result.version);

    // UI Step-Up downgrade PRO -> FREE preserving rules_used=5 & preserved capabilities
    setStep('C07_PLAN_DOWNGRADE');
    await ownerPage.clickWhenEnabled('[data-testid="plans-refresh-btn"]');
    await ownerPage.waitPlansSettled();
    await ownerPage.waitForCondition(
      `(document.querySelector('[data-testid="plans-tier-badge"]')?.innerText || '').includes('PRO')`,
      'plans-tier-badge shows PRO',
      12_000,
    );
    await ownerPage.selectOptionWhenPresent('[data-testid="plans-target-tier-select"]', 'FREE');
    await ownerPage.clickWhenEnabled('[data-testid="plans-stepup-btn"]');
    await ownerPage.clickWhenEnabled('[data-testid="plans-change-btn"]');
    await ownerPage.waitForCondition(
      `(document.querySelector('[data-testid="plans-tier-badge"]')?.innerText || '').includes('FREE')`,
      'plans-tier-badge shows FREE after downgrade',
      15_000,
    );

    const entAfter = await ownerPage.browserContractCall(
      'CR-03.entitlements.read.v1',
      { request_id: randId('req-er1'), scope: alphaScope, input: {} },
      { includeCsrf: false },
    );
    const e1 = entAfter.json?.result;
    const preserved = e1?.downgrade_preserved_capabilities || [];
    assert(
      entAfter.status === 200
        && e1?.plan_tier === 'FREE'
        && e1?.rules_used === 5
        && e1?.downgrade_preserved_data === true
        && e1?.entitlement_grants_admin_rights === false
        && e1?.billing_payments_enabled === false
        && preserved.includes('read')
        && preserved.includes('support')
        && preserved.includes('export')
        && preserved.includes('correction'),
      `C07 downgrade preservation mismatch: ${JSON.stringify(e1)}`,
    );

    // Verify plan transitions never escalated regular owner into OP lane
    const postPlanOpDeny = await ownerPage.browserContractCall(
      'CR-14.op.case.open.v1',
      {
        request_id: randId('req-ppod'),
        scope: alphaScope,
        input: { ticket_id: t1Id, reason: 'Post-plan escalation check', target_resource_id: 'res-alpha-1', duration_seconds: 300 },
        idempotency_key: randId('idem-ppod'),
        expected_version: 1,
      },
      { expectError: true },
    );
    assert(postPlanOpDeny.status === 403, `C07 regular owner must still be denied OP lane after plan transitions, got ${postPlanOpDeny.status}`);

    await ownerPage.evalJs(`window.scrollTo(0, 0)`);
    await sleep(120);
    await ownerPage.captureScreenshot('07_plans_entitlements.png', 320, 320);

    await ownerPage.assertCleanRuntime('PHASE1_OWNER');
    await ownerPage.assertNoSecretLeaks('PHASE1_OWNER');
    await memberPage.assertCleanRuntime('PHASE1_MEMBER');
    await modPage.assertCleanRuntime('PHASE1_MOD');
  } finally {
    await ownerPage.close();
    await modPage.close();
    await memberPage.close();
  }

  fs.writeFileSync(
    opts.stateFile,
    JSON.stringify(
      {
        t1Id,
        tAppealId,
        opCaseId,
        opJitId,
        reservationId,
        planId,
        capturedHashes,
      },
      null,
      2,
    ),
    { mode: 0o600 },
  );
}

// ============================================================================
// Phase 2: Core Instance #2 on Fresh Port After SIGTERM Restart (C07..C10 + PNGs 08..10)
// ============================================================================

async function runPhase2(browser, opts) {
  setStep('C07_POST_RESTART');
  assert(fs.existsSync(opts.stateFile), 'Phase 2 requires state file from Phase 1');
  const persisted = JSON.parse(fs.readFileSync(opts.stateFile, 'utf8'));
  const alphaScope = { kind: 'TENANT', tenant_id: 'proj-alpha' };
  const capturedHashes = { ...(persisted.capturedHashes || {}) };

  const ownerPage = await browser.newIsolatedPage(opts.baseUrl, opts.screenshotDir, { width: 390, height: 844 }, capturedHashes);
  try {
    await ownerPage.loginPersona('owner', 'home-owner');

    // Verify all persisted Phase 1 state survived SIGTERM + fresh loopback port restart
    const projPost = await ownerPage.browserContractCall(
      'CR-19.portal.projection.v1',
      { request_id: randId('req-post'), scope: alphaScope, input: {} },
      { includeCsrf: false },
    );
    const pRes = projPost.json?.result;
    const t1Post = (pRes?.tickets || []).find((t) => t.ticket_id === persisted.t1Id);
    const tAppealPost = (pRes?.tickets || []).find((t) => t.ticket_id === persisted.tAppealId);
    const rAppealPost = (pRes?.appealable_restrictions || []).find((r) => r.restriction_id === 'restr-appeal-1');
    const rSiblingPost = (pRes?.appealable_restrictions || []).find((r) => r.restriction_id === 'restr-sibling-2');
    const hPost = (pRes?.handle_records || []).find((h) => h.normalized_handle === 'nova_handle');
    const entPost = pRes?.entitlements;

    assert(
      projPost.status === 200
        && pRes?.uid_active === true
        && pRes?.own_profile === null
        && Number(pRes?.deleted_watermark || 0) >= 1
        && Number(pRes?.cache_ack_generation || 0) >= 1
        && t1Post?.state === 'REOPENED'
        && tAppealPost?.appeal_decision === 'OVERTURN'
        && rAppealPost?.status === 'OVERTURNED'
        && rSiblingPost?.status === 'ACTIVE'
        && Number(hPost?.generation) === 2
        && hPost?.state === 'CLAIMED'
        && entPost?.plan_tier === 'FREE'
        && Number(entPost?.rules_used) >= 5
        && entPost?.entitlement_grants_admin_rights === false
        && entPost?.billing_payments_enabled === false
        && entPost?.downgrade_preserved_data === true
        && Array.isArray(pRes?.audit_log)
        && pRes.audit_log.length >= 10,
      `C07 post-restart durability mismatch: t1=${t1Post?.state} appeal=${rAppealPost?.status} sib=${rSiblingPost?.status} hgen=${hPost?.generation} tier=${entPost?.plan_tier} rules=${entPost?.rules_used} audit=${pRes?.audit_log?.length}`,
    );
    console.log('DEV36_CRITERION_07=PASS');

    // --------------------------------------------------------------------------
    // C08: Exact 320x640 Mobile Layout Across All 3 Portal Views
    // --------------------------------------------------------------------------
    setStep('C08_MOBILE_320PX');
    await ownerPage.setViewport(320, 640);
    await sleep(140);

    await ownerPage.clickWhenEnabled('[data-testid="nav-support"]');
    await ownerPage.waitSupportSettled();
    await ownerPage.assertNoHorizontalOverflow('C08_320_SUPPORT', true);

    await ownerPage.clickWhenEnabled('[data-testid="nav-profile"]');
    await ownerPage.waitProfileSettled();
    await ownerPage.assertNoHorizontalOverflow('C08_320_PROFILE', true);

    await ownerPage.clickWhenEnabled('[data-testid="nav-plans"]');
    await ownerPage.waitPlansSettled();
    await ownerPage.assertNoHorizontalOverflow('C08_320_PLANS', true);

    await ownerPage.clickWhenEnabled('[data-testid="nav-support"]');
    await ownerPage.waitSupportSettled();
    await ownerPage.evalJs(`window.scrollTo(0, 0)`);
    await sleep(120);
    await ownerPage.captureScreenshot('08_mobile_320px.png', 320, 320, 320);
    console.log('DEV36_CRITERION_08=PASS');

    // --------------------------------------------------------------------------
    // C09: Desktop 1280x800 Layout + Keyboard Tab Focus + Offline Banner Recovery
    // --------------------------------------------------------------------------
    setStep('C09_DESKTOP_OFFLINE');
    await ownerPage.setViewport(1280, 800);
    await sleep(140);

    await ownerPage.assertNoHorizontalOverflow('C09_DESK_SUPPORT', false);
    await ownerPage.clickWhenEnabled('[data-testid="nav-profile"]');
    await ownerPage.waitProfileSettled();
    await ownerPage.assertNoHorizontalOverflow('C09_DESK_PROFILE', false);
    await ownerPage.clickWhenEnabled('[data-testid="nav-plans"]');
    await ownerPage.waitPlansSettled();
    await ownerPage.assertNoHorizontalOverflow('C09_DESK_PLANS', false);

    await ownerPage.evalJs(`document.body.focus()`);
    const focused = [];
    for (let i = 0; i < 6; i += 1) {
      await ownerPage.send('Input.dispatchKeyEvent', { type: 'keyDown', key: 'Tab', code: 'Tab', windowsVirtualKeyCode: 9 });
      await ownerPage.send('Input.dispatchKeyEvent', { type: 'keyUp', key: 'Tab', code: 'Tab', windowsVirtualKeyCode: 9 });
      const active = await ownerPage.evalJs(`document.activeElement?.getAttribute('data-testid') || document.activeElement?.tagName || ''`);
      if (active) focused.push(active);
    }
    assert(new Set(focused).size >= 2, `C09 Tab focus insufficient: ${JSON.stringify(focused)}`);

    await ownerPage.evalJs(`window.scrollTo(0, 0)`);
    await sleep(120);
    await ownerPage.captureScreenshot('09_desktop_portal.png', 1200, 600);

    // Offline limited banner recovery on /app/support
    await ownerPage.clickWhenEnabled('[data-testid="nav-support"]');
    await ownerPage.waitSupportSettled();
    ownerPage.allowExpectedNetworkErrors = true;
    try {
      await ownerPage.send('Network.emulateNetworkConditions', { offline: true, latency: 0, downloadThroughput: 0, uploadThroughput: 0 });
      await ownerPage.clickWhenEnabled('[data-testid="support-refresh-btn"]');
      await ownerPage.waitForSelector('[data-testid="support-offline-banner"]', 12_000);
    } finally {
      await ownerPage.send('Network.emulateNetworkConditions', { offline: false, latency: 0, downloadThroughput: -1, uploadThroughput: -1 });
      await sleep(350);
      ownerPage.allowExpectedNetworkErrors = false;
    }
    await ownerPage.clickWhenEnabled('[data-testid="support-refresh-btn"]');
    await ownerPage.waitForCondition(
      `!document.querySelector('[data-testid="support-offline-banner"]')`,
      'support-offline-banner cleared after reconnect',
      15_000,
    );
    await ownerPage.waitSupportSettled();
    console.log('DEV36_CRITERION_09=PASS');

    // --------------------------------------------------------------------------
    // C10: Pure English Locale Across All 3 Portal Views + Clean Runtime + Matrix JSON
    // --------------------------------------------------------------------------
    setStep('C10_TOGGLE_EN');
    await ownerPage.setViewport(390, 844);
    await sleep(140);
    await ownerPage.clickWhenEnabled('[data-testid="lang-quick-toggle"]');

    const assertPureEnglishView = async (viewTestId, label, prefix) => {
      setStep(`${prefix}_BTN`);
      await ownerPage.waitForCondition(
        `(() => { const b = document.querySelector('[data-testid="lang-quick-toggle"]'); return Boolean(b && !b.disabled); })()`,
        `EN ${label} lang toggle enabled`,
        15_000,
      );
      setStep(`${prefix}_LEN`);
      await ownerPage.waitForCondition(
        `((document.querySelector('[data-testid="${viewTestId}"]')?.innerText || '').length > 40)`,
        `EN ${label} innerText len > 40`,
        15_000,
      );
      setStep(`${prefix}_CYR_HDR`);
      await ownerPage.waitForCondition(
        `!/[А-Яа-яЁё]/.test(document.querySelector('header')?.innerText || '')`,
        `EN ${label} header 0 Cyrillic`,
        15_000,
      );
      setStep(`${prefix}_CYR_VIEW`);
      try {
        await ownerPage.waitForCondition(
          `!/[А-Яа-яЁё]/.test(document.querySelector('[data-testid="${viewTestId}"]')?.innerText || '')`,
          `EN ${label} view 0 Cyrillic`,
          15_000,
        );
      } catch (err) {
        const cyrPanel = await ownerPage.evalJs(`(() => {
          const hasCyr = (tid) => /[А-Яа-яЁё]/.test(document.querySelector('[data-testid="' + tid + '"]')?.innerText || '');
          if (hasCyr('profile-privacy-panel')) return 'PRIV';
          if (hasCyr('handle-registry-panel')) return 'HNDL';
          if (hasCyr('plans-entitlements-panel')) return 'PLAN';
          if (hasCyr('support-tickets-panel')) return 'TCKT';
          if (hasCyr('support-op-panel')) return 'OP';
          return 'SHELL';
        })()`).catch(() => 'SHELL');
        setStep(`${prefix}_CYR_${cyrPanel}`);
        throw err;
      }
      setStep(`${prefix}_RAWKEY`);
      const viewTxt = await ownerPage.evalJs(`document.querySelector('[data-testid="${viewTestId}"]')?.innerText || ''`);
      const hdrTxt = await ownerPage.evalJs(`document.querySelector('header')?.innerText || ''`);
      assert(!/[А-Яа-яЁё]/.test(viewTxt), `C10 Cyrillic leaked in ${label}`);
      assert(!/[А-Яа-яЁё]/.test(hdrTxt), `C10 Cyrillic leaked in header on ${label}`);
      const cleaned = viewTxt.replace(/CR-\d+\.[a-z0-9_.-]+\.v\d+/gi, '');
      const m = cleaned.match(/\b(common|support|profile|plans|i18n|errors)\.[a-z]+\.[a-z]+/i);
      if (m) {
        setStep(`${prefix}_KEY_${m[1].toUpperCase()}`);
        assert(false, `C10 raw i18n key leaked in ${label}: ${m[0]}`);
      }
    };

    setStep('C10_EN_SUPPORT');
    await ownerPage.waitSupportSettled();
    await assertPureEnglishView('support-view', 'support-view', 'C10_SU');
    await sleep(150);

    setStep('C10_PR_CLICK');
    await ownerPage.clickWhenEnabled('[data-testid="nav-profile"]');
    setStep('C10_PR_SETTLE');
    try {
      await ownerPage.waitProfileSettled();
    } catch (err) {
      const stTag = await ownerPage.evalJs(`(() => {
        const has = (tid) => Boolean(document.querySelector('[data-testid="' + tid + '"]'));
        if (has('profile-loading-state')) return 'C10_PR_ST_LOAD';
        if (has('profile-error-state')) return 'C10_PR_ST_ERR';
        if (has('profile-forbidden-state')) return 'C10_PR_ST_FORB';
        if (has('profile-offline-banner')) return 'C10_PR_ST_OFF';
        if (has('support-view')) return 'C10_PR_ST_SUP';
        if (has('profile-view') && !has('profile-privacy-panel')) return 'C10_PR_ST_NOPRV';
        if (has('profile-view') && !has('handle-registry-panel')) return 'C10_PR_ST_NOHND';
        return 'C10_PR_ST_OTH';
      })()`).catch(() => 'C10_PR_ST_OTH');
      setStep(stTag);
      throw err;
    }
    await assertPureEnglishView('profile-view', 'profile-view', 'C10_PR');
    await sleep(150);

    setStep('C10_EN_PLANS');
    await ownerPage.clickWhenEnabled('[data-testid="nav-plans"]');
    await ownerPage.waitPlansSettled();
    await assertPureEnglishView('plans-view', 'plans-view', 'C10_PL');
    await sleep(150);

    setStep('C10_EN_FINAL');
    await ownerPage.clickWhenEnabled('[data-testid="nav-support"]');
    await ownerPage.waitSupportSettled();
    await assertPureEnglishView('support-view', 'support-view-final', 'C10_SF');
    await sleep(150);

    setStep('C10_PNG_10');
    await ownerPage.evalJs(`window.scrollTo(0, 0)`);
    await sleep(120);
    await ownerPage.captureScreenshot('10_english_portal.png', 320, 320);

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
    features: {
      'FC-SUPPORT-CREATE': 'PASS',
      'FC-SUPPORT-LIST': 'PASS',
      'FC-SUPPORT-ASSIGN': 'PASS',
      'FC-SUPPORT-REPLY': 'PASS',
      'FC-SUPPORT-ESCALATE': 'PASS',
      'FC-SUPPORT-CLOSE': 'PASS',
      'FC-SUPPORT-REOPEN': 'PASS',
      'FC-SUPPORT-APPEAL': 'PASS',
      'FC-SUPPORT-HOURS': 'PASS',
      'FC-DIAG-CASE-LINK': 'PASS',
      'FC-OP-JIT': 'PASS',
      'FC-PROFILE-CREATE': 'PASS',
      'FC-PROFILE-READ': 'PASS',
      'FC-PROFILE-UPDATE': 'PASS',
      'FC-PROFILE-PUBLISH': 'PASS',
      'FC-PROFILE-WITHDRAW': 'PASS',
      'FC-PROFILE-DELETE': 'PASS',
      'FC-HANDLE-AVAILABILITY': 'PASS',
      'FC-HANDLE-CLAIM': 'PASS',
      'FC-HANDLE-RELEASE': 'PASS',
      'FC-HANDLE-REISSUE': 'PASS',
      'FC-PLAN-ENTITLEMENT': 'PASS',
      'FC-PLAN-QUOTA': 'PASS',
      'FC-PLAN-CHANGE': 'PASS',
    },
    support_visibility_isolated: true,
    appeal_measure_isolated: true,
    op_jit_independent_verified: true,
    profile_uid_separated: true,
    handle_reissue_generation_verified: true,
    plan_downgrade_preserved: true,
    entitlement_no_admin_escalation: true,
    restart_persisted: true,
    scenarios_count: 10,
    matrix: {
      c01_delivery_csp_deeplinks_support_workspace_and_rbac: 'PASS',
      c02_support_ticket_lifecycle_internal_isolation_and_cas_reopen: 'PASS',
      c03_appeal_submission_and_measure_isolated_review: 'PASS',
      c04_diag_link_op_case_independent_jit_redacted_read_and_revoke: 'PASS',
      c05_voluntary_profile_uid_separation_minimization_withdraw_delete: 'PASS',
      c06_global_handle_availability_claim_quarantine_stepup_reissue_gen2: 'PASS',
      c07_freemium_plans_quotas_stepup_downgrade_and_pg_restart_durability: 'PASS',
      c08_mobile_320px_zero_overflow_touch_targets_all_portal_views: 'PASS',
      c09_desktop_1280px_tab_focus_and_offline_banner_recovery: 'PASS',
      c10_english_locale_clean_runtime_zero_leaks_and_10_distinct_pngs: 'PASS',
    },
  };
  console.log(`DEV36_PORTAL_MATRIX_JSON=${JSON.stringify(matrixPayload)}`);
  console.log('DEV36_CRITERION_10=PASS');
  console.log('TELEGRAM_LIVE_GUI_NOT_RUN=true');
}

async function main() {
  const opts = parseArgs(process.argv);
  const _adapterToken = readAdapterToken(opts.adapterSecretFile);
  const chromePath = findChromeBinary(opts.chromeBin);
  const debugPort = await allocateLoopbackPort();
  const userDataDir = path.join(
    path.dirname(opts.stateFile),
    `chrome-profile-dev36-p${opts.phase}-${crypto.randomBytes(4).toString('hex')}`,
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
  console.error(`DEV36_BROWSER_FAIL: ${currentStepTag}: ${msg}`);
  process.exit(1);
});
