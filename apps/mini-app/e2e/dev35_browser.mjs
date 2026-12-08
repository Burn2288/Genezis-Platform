#!/usr/bin/env node
/**
 * DEV-35 Combined Functional Detectors & Newcomer/Raid Protection Browser E2E
 * (`dev35_browser.mjs`).
 *
 * Pure Node 22.14.0 ESM (zero npm dependencies).
 * Exercises all 10 DEV-35 scenarios (`C01`–`C10`) and all 4 features
 * (`FC-MOD-ANTI-SPAM`, `FC-MOD-ANTI-PROFANITY`, `FC-MOD-ANTI-FLOOD`,
 * `FC-MOD-NEWCOMER-RAID`) against real `--release genezis-core` + isolated TLS
 * PostgreSQL across a real `SIGTERM` Core restart onto a fresh loopback port,
 * capturing 10 distinct validated clean PNG screenshots.
 */

import crypto from 'node:crypto';
import fs from 'node:fs';
import net from 'node:net';
import path from 'node:path';
import process from 'node:process';
import { spawn } from 'node:child_process';

const PNG_MAGIC = Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]);
const RAW_FLOOD_PRIVACY_CANARY = 'SECRET_RAW_FLOOD_TEXT_NEVER_PERSIST';
const REQUIRED_SCREENSHOTS = [
  '01_protection_workspace.png',
  '02_anti_spam_review.png',
  '03_anti_profanity_review.png',
  '04_anti_flood_sliding_window.png',
  '05_rolling_24h_suppression.png',
  '06_newcomer_raid_protection.png',
  '07_post_restart_protection.png',
  '08_mobile_320px.png',
  '09_desktop_protection.png',
  '10_english_protection.png',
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
    phase: process.env.DEV35_PHASE === 'phase2' ? 2 : 1,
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
    process.env.DEV35_CHROME_BIN,
    process.env.DEV35_TEST_CHROME_BIN,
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

  async mintStepUpProof(tenantId, intentCommandId, intentTargetId) {
    const scope = { kind: 'TENANT', tenant_id: tenantId };
    const intentId = randId('intent-det');
    const challengeId = randId('chg-det');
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
    assert(startRes.status === 200 && typeof startRes.json?.result?.authorization_url === 'string', `stepup start failed: ${startRes.status}`);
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
    assert(compRes.status === 200 && typeof compRes.json?.result?.factor_receipt_id === 'string', `stepup complete failed: ${compRes.status}`);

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
    assert(estRes.status === 200 && typeof estRes.json?.result?.reference_id === 'string', `stepup establish failed: ${estRes.status}`);
    return estRes.json.result.reference_id;
  }

  async waitProtectionSettled() {
    await this.waitForCondition(
      `!document.querySelector('[data-testid="protection-loading-state"]') && Boolean(document.querySelector('[data-testid="protection-view"]')) && Boolean(document.querySelector('[data-testid="anti-spam-profanity-panel"]')) && Boolean(document.querySelector('[data-testid="anti-flood-panel"]')) && Boolean(document.querySelector('[data-testid="newcomer-raid-panel"]'))`,
      'protection view settled',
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
    console.log(`DEV35_SCREENSHOT ${filename} bytes=${buf.length} dims=${width}x${height} sha256=${sha256}`);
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
  console.log(`DEV35_BROWSER_VERSIONS node=${process.version} chrome=${browser.browserVersion}`);
  const alphaScope = { kind: 'TENANT', tenant_id: 'proj-alpha' };
  const alphaPrimaryScope = { kind: 'TENANT', tenant_id: 'proj-alpha', resource_id: 'res-alpha-1' };
  const capturedHashes = {};

  // C01: Launch/CSP + /app/protection + non-claim banner + RBAC
  setStep('C01_PROTECTION_WORKSPACE');
  const htmlRes = await httpJson(`${opts.baseUrl}/app/`, { method: 'GET' });
  assert(htmlRes.status === 200, `C01_HTML expected 200, got ${htmlRes.status}`);
  const csp = htmlRes.headers.get('content-security-policy') || '';
  assert(csp.includes("default-src 'self'") && !csp.includes('unsafe-eval'), 'C01_CSP invalid');
  const spaRes = await httpJson(`${opts.baseUrl}/app/protection`, { method: 'GET' });
  assert(spaRes.status === 200 && (spaRes.headers.get('content-type') || '').includes('text/html'), 'C01_SPA /app/protection');
  const vendorRes = await httpJson(`${opts.baseUrl}/app/vendor/telegram-web-app.js`, { method: 'GET' });
  assert(vendorRes.status === 200 && (vendorRes.headers.get('cache-control') || '').includes('immutable'), 'C01_VENDOR');

  const memberDenyPage = await browser.newIsolatedPage(opts.baseUrl, opts.screenshotDir, { width: 390, height: 844 }, capturedHashes);
  try {
    await memberDenyPage.loginSyntheticApi('member');
    const mr = await memberDenyPage.browserContractCall(
      'CR-18.detectors.projection.v1',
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
      'CR-18.detectors.projection.v1',
      { request_id: randId('req'), scope: alphaScope, input: { resource_id: 'res-alpha-1' } },
      { includeCsrf: false, expectError: true },
    );
    assert(ar.status === 404 || ar.status === 403, `C01_APPLICANT_DENY expected 404 or 403, got ${ar.status}`);
  } finally {
    await applicantDenyPage.close();
  }

  const foreignPage = await browser.newIsolatedPage(opts.baseUrl, opts.screenshotDir, { width: 390, height: 844 }, capturedHashes);
  try {
    await foreignPage.loginSyntheticApi('foreign_owner');
    const fr = await foreignPage.browserContractCall(
      'CR-18.detectors.projection.v1',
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
    const mp = await modRbacPage.browserContractCall(
      'CR-18.detectors.projection.v1',
      { request_id: randId('req'), scope: alphaScope, input: { resource_id: 'res-alpha-1' } },
      { includeCsrf: false },
    );
    assert(mp.status === 200, `C01_MOD_PROJ expected 200, got ${mp.status}`);
    const stVer = Math.max(1, Number(mp.json?.result?.state_version || 1));

    // Mod allowed evaluate
    const me = await modRbacPage.browserContractCall('CR-18.rule.evaluate.v1', {
      request_id: randId('req'),
      scope: alphaPrimaryScope,
      input: {
        policy_kind: 'ANTI_SPAM',
        resource_id: 'res-alpha-1',
        subject_id: 'subj-dev35-mod-eval',
        event_id: randId('evt-mod'),
        message_text: 'Check promo-spam.invalid link',
        has_link: true,
        now_ms: 1797200000000,
      },
      idempotency_key: randId('idem'),
      expected_version: stVer,
    });
    assert(me.status === 200 && me.json?.result?.state === 'MATCH' && Boolean(me.json?.result?.review_item_id), `C01_MOD_EVAL failed: ${me.status}`);
    const modRevId = me.json.result.review_item_id;
    const verAfterModEval = Math.max(1, Number(me.json.result.state_version || stVer + 1));

    // Mod denied 403 on add_subject_exception=true
    const modAddExcDeny = await modRbacPage.browserContractCall(
      'CR-18.detectors.review.decide.v1',
      {
        request_id: randId('req'),
        scope: alphaPrimaryScope,
        input: {
          review_item_id: modRevId,
          decision: 'FALSE_POSITIVE',
          reason: 'Moderator should not add subject exception',
          add_subject_exception: true,
        },
        idempotency_key: randId('idem'),
        expected_version: verAfterModEval,
      },
      { expectError: true },
    );
    assert(modAddExcDeny.status === 403, `C01_MOD_ADD_EXC expected 403, got ${modAddExcDeny.status}`);

    // Mod allowed review decide without add_subject_exception
    const modDecOk = await modRbacPage.browserContractCall('CR-18.detectors.review.decide.v1', {
      request_id: randId('req'),
      scope: alphaPrimaryScope,
      input: {
        review_item_id: modRevId,
        decision: 'CONFIRMED',
        reason: 'Confirmed by moderator',
      },
      idempotency_key: randId('idem'),
      expected_version: verAfterModEval,
    });
    assert(modDecOk.status === 200 && modDecOk.json?.result?.decision === 'CONFIRMED', `C01_MOD_DECIDE failed: ${modDecOk.status}`);

    // Mod denied 403 on policy.update, protection.start, protection.stop
    const modPolDeny = await modRbacPage.browserContractCall(
      'CR-18.detectors.policy.update.v1',
      {
        request_id: randId('req'),
        scope: alphaPrimaryScope,
        input: { resource_id: 'res-alpha-1', policy_kind: 'ANTI_SPAM', add_allowlist_subject: 'subj-x' },
        idempotency_key: randId('idem'),
        expected_version: Math.max(1, Number(modDecOk.json?.result?.state_version || 1)),
      },
      { expectError: true },
    );
    assert(modPolDeny.status === 403, `C01_MOD_POLICY_DENY expected 403, got ${modPolDeny.status}`);

    const modStartDeny = await modRbacPage.browserContractCall(
      'CR-18.protection.start.v1',
      {
        request_id: randId('req'),
        scope: alphaPrimaryScope,
        input: { resource_id: 'res-alpha-1', duration_seconds: 900, reason_code: 'MANUAL_RAID', activated_at_ms: 1797249600000 },
        idempotency_key: randId('idem'),
        expected_version: Math.max(1, Number(modDecOk.json?.result?.state_version || 1)),
      },
      { expectError: true },
    );
    assert(modStartDeny.status === 403, `C01_MOD_START_DENY expected 403, got ${modStartDeny.status}`);

    const modStopDeny = await modRbacPage.browserContractCall(
      'CR-18.protection.stop.v1',
      {
        request_id: randId('req'),
        scope: alphaPrimaryScope,
        input: { resource_id: 'res-alpha-1', mode_id: 'mode-none', stopped_at_ms: 1797249660000 },
        idempotency_key: randId('idem'),
        expected_version: Math.max(1, Number(modDecOk.json?.result?.state_version || 1)),
      },
      { expectError: true },
    );
    assert(modStopDeny.status === 403, `C01_MOD_STOP_DENY expected 403, got ${modStopDeny.status}`);
  } finally {
    await modRbacPage.close();
  }

  let spamReviewId = '';
  let expiredModeId = '';
  let stoppedModeId = '';

  const ownerPage = await browser.newIsolatedPage(opts.baseUrl, opts.screenshotDir, { width: 390, height: 844 }, capturedHashes);
  try {
    await ownerPage.loginPersona('owner', 'home-owner');
    await ownerPage.clickWhenEnabled('[data-testid="nav-protection"]');
    await ownerPage.waitProtectionSettled();
    await ownerPage.waitForSelector('[data-testid="protection-nonclaim-banner"]');
    await ownerPage.scrollBelowHeader('[data-testid="protection-view"]', { extraGap: 8 });
    await ownerPage.captureScreenshot('01_protection_workspace.png', 320, 320);
    console.log('DEV35_CRITERION_01=PASS');

    // C02: Anti-Spam Review + Text Exception + Allowlist + FALSE_POSITIVE disposition + CAS 409
    setStep('C02_ANTI_SPAM_REVIEW');
    await ownerPage.selectOptionWhenPresent('[data-testid="detector-policy-kind-select"]', 'ANTI_SPAM');
    await ownerPage.fillTextField('[data-testid="detector-subject-input"]', 'subj-dev35-spammer');
    await ownerPage.fillTextField('[data-testid="detector-event-id-input"]', 'evt-dev35-spam-1');
    await ownerPage.fillTextField('[data-testid="detector-message-input"]', 'Special offer at promo-spam.invalid now');
    await ownerPage.clickWhenEnabled('[data-testid="detector-evaluate-btn"]');
    await ownerPage.waitForCondition(
      `/MATCH/i.test(document.querySelector('[data-testid="detector-eval-result-badge"]')?.textContent || '')`,
      'anti-spam MATCH rendered',
      15_000,
    );

    const projC02 = await ownerPage.browserContractCall(
      'CR-18.detectors.projection.v1',
      { request_id: randId('req'), scope: alphaScope, input: { resource_id: 'res-alpha-1' } },
      { includeCsrf: false },
    );
    let curVer = Math.max(1, Number(projC02.json?.result?.state_version || 1));
    const spamItem = (projC02.json?.result?.review_items || []).find(
      (r) => r.subject_id === 'subj-dev35-spammer' && r.source_kind === 'ANTI_SPAM' && r.decision === 'PENDING',
    );
    assert(Boolean(spamItem && spamItem.action_intent === 'REVIEW'), `C02_SPAM_REVIEW missing: ${JSON.stringify(projC02.json?.result?.review_items)}`);
    spamReviewId = spamItem.review_item_id;
    await ownerPage.waitForSelector(`[data-testid="detector-review-row-${spamReviewId}"]`, 15_000);

    // Explicit text exception `docs.genezis.example` -> NO_MATCH
    const textExcRes = await ownerPage.browserContractCall('CR-18.rule.evaluate.v1', {
      request_id: randId('req'),
      scope: alphaPrimaryScope,
      input: {
        policy_kind: 'ANTI_SPAM',
        resource_id: 'res-alpha-1',
        subject_id: 'subj-dev35-spammer',
        event_id: randId('evt-texc'),
        message_text: 'Read docs.genezis.example about promo-spam.invalid',
        has_link: true,
        now_ms: 1797200001000,
      },
      idempotency_key: randId('idem'),
      expected_version: curVer,
    });
    assert(
      textExcRes.status === 200
        && textExcRes.json?.result?.state === 'NO_MATCH'
        && textExcRes.json?.result?.exemption_reason === 'TEXT_EXCEPTION',
      `C02_TEXT_EXCEPTION mismatch: ${JSON.stringify(textExcRes.json)}`,
    );
    curVer = Math.max(1, Number(textExcRes.json.result.state_version || curVer));

    // Seeded allowlist subject `subj-alpha-trusted` -> NO_MATCH
    const allowRes = await ownerPage.browserContractCall('CR-18.rule.evaluate.v1', {
      request_id: randId('req'),
      scope: alphaPrimaryScope,
      input: {
        policy_kind: 'ANTI_SPAM',
        resource_id: 'res-alpha-1',
        subject_id: 'subj-alpha-trusted',
        event_id: randId('evt-allow'),
        message_text: 'Checking promo-spam.invalid as trusted admin',
        has_link: true,
        now_ms: 1797200002000,
      },
      idempotency_key: randId('idem'),
      expected_version: curVer,
    });
    assert(
      allowRes.status === 200
        && allowRes.json?.result?.state === 'NO_MATCH'
        && allowRes.json?.result?.exemption_reason === 'SUBJECT_ALLOWLIST',
      `C02_ALLOWLIST mismatch: ${JSON.stringify(allowRes.json)}`,
    );
    curVer = Math.max(1, Number(allowRes.json.result.state_version || curVer));

    // Decide FALSE_POSITIVE with add_subject_exception=true -> subject allowlisted -> subsequent eval NO_MATCH
    const fpRes = await ownerPage.browserContractCall('CR-18.detectors.review.decide.v1', {
      request_id: randId('req'),
      scope: alphaPrimaryScope,
      input: {
        review_item_id: spamReviewId,
        decision: 'FALSE_POSITIVE',
        reason: 'Verified benign partner link',
        add_subject_exception: true,
      },
      idempotency_key: randId('idem'),
      expected_version: curVer,
    });
    assert(
      fpRes.status === 200 && fpRes.json?.result?.decision === 'FALSE_POSITIVE' && fpRes.json?.result?.subject_allowlisted === true,
      `C02_FALSE_POSITIVE failed: ${JSON.stringify(fpRes.json)}`,
    );
    curVer = Math.max(1, Number(fpRes.json.result.state_version || curVer + 1));

    const postFpEval = await ownerPage.browserContractCall('CR-18.rule.evaluate.v1', {
      request_id: randId('req'),
      scope: alphaPrimaryScope,
      input: {
        policy_kind: 'ANTI_SPAM',
        resource_id: 'res-alpha-1',
        subject_id: 'subj-dev35-spammer',
        event_id: randId('evt-postfp'),
        message_text: 'Special offer at promo-spam.invalid now',
        has_link: true,
        now_ms: 1797200003000,
      },
      idempotency_key: randId('idem'),
      expected_version: curVer,
    });
    assert(
      postFpEval.status === 200
        && postFpEval.json?.result?.state === 'NO_MATCH'
        && postFpEval.json?.result?.exemption_reason === 'SUBJECT_ALLOWLIST',
      `C02_POST_FP_NO_MATCH mismatch: ${JSON.stringify(postFpEval.json)}`,
    );
    curVer = Math.max(1, Number(postFpEval.json.result.state_version || curVer));

    // Stale CAS on policy.update -> 409 VERSION_CONFLICT
    const casDeny = await ownerPage.browserContractCall(
      'CR-18.detectors.policy.update.v1',
      {
        request_id: randId('req'),
        scope: alphaPrimaryScope,
        input: { resource_id: 'res-alpha-1', policy_kind: 'ANTI_SPAM', add_text_exception: 'stale.example' },
        idempotency_key: randId('idem'),
        expected_version: 1,
      },
      { expectError: true },
    );
    assert(casDeny.status === 409, `C02_CAS_409 expected 409, got ${casDeny.status}`);

    await ownerPage.clickWhenEnabled('[data-testid="protection-refresh-btn"]');
    await ownerPage.waitProtectionSettled();
    await ownerPage.scrollBelowHeader(`[data-testid="detector-review-row-${spamReviewId}"]`, { extraGap: 12 });
    await ownerPage.captureScreenshot('02_anti_spam_review.png', 320, 320);
    console.log('DEV35_CRITERION_02=PASS');

    // C03: Anti-Profanity Locale Isolation (RU raw token untouched across UI RU<->EN toggle, quoted context exempt -> NO_MATCH, EN token -> MATCH)
    setStep('C03_ANTI_PROFANITY_REVIEW');
    await ownerPage.selectOptionWhenPresent('[data-testid="detector-policy-kind-select"]', 'ANTI_PROFANITY');
    await ownerPage.selectOptionWhenPresent('[data-testid="detector-profanity-locale-select"]', 'RU');
    await ownerPage.waitForCondition(
      `(document.querySelector('[data-testid="detector-raw-token-preview"]')?.textContent || '').includes('плохослово_синтетик')`,
      'RU raw profanity token rendered verbatim',
      10_000,
    );

    // Toggle UI locale RU -> EN and verify RU raw token stays verbatim (never translated)
    await ownerPage.clickWhenEnabled('[data-testid="lang-quick-toggle"]');
    await ownerPage.waitForCondition(
      `(() => {
        const h = document.querySelector('[data-testid="protection-view"] h1')?.textContent || '';
        const tok = document.querySelector('[data-testid="detector-raw-token-preview"]')?.textContent || '';
        return /Detectors/i.test(h) && tok.includes('плохослово_синтетик');
      })()`,
      'UI EN with verbatim RU raw token preserved',
      12_000,
    );
    // Toggle back EN -> RU
    await ownerPage.clickWhenEnabled('[data-testid="lang-quick-toggle"]');
    await ownerPage.waitForCondition(
      `/Детекторы/i.test(document.querySelector('[data-testid="protection-view"] h1')?.textContent || '')`,
      'UI toggled back to RU',
      12_000,
    );

    // Evaluate RU profanity token via UI -> MATCH
    await ownerPage.fillTextField('[data-testid="detector-subject-input"]', 'subj-dev35-prof-ru');
    await ownerPage.fillTextField('[data-testid="detector-event-id-input"]', 'evt-dev35-prof-ru-1');
    await ownerPage.fillTextField('[data-testid="detector-message-input"]', 'Сообщение содержит плохослово_синтетик');
    await ownerPage.setCheckbox('[data-testid="detector-context-exempt-checkbox"]', false);
    await ownerPage.clickWhenEnabled('[data-testid="detector-evaluate-btn"]');
    await ownerPage.waitForCondition(
      `/MATCH/i.test(document.querySelector('[data-testid="detector-eval-result-badge"]')?.textContent || '')`,
      'RU profanity MATCH rendered',
      15_000,
    );

    const projC03 = await ownerPage.browserContractCall(
      'CR-18.detectors.projection.v1',
      { request_id: randId('req'), scope: alphaScope, input: { resource_id: 'res-alpha-1' } },
      { includeCsrf: false },
    );
    curVer = Math.max(1, Number(projC03.json?.result?.state_version || curVer));

    // Quoted / context-exempt RU -> NO_MATCH (QUOTED_CONTEXT_EXEMPT)
    const quotedRes = await ownerPage.browserContractCall('CR-18.rule.evaluate.v1', {
      request_id: randId('req'),
      scope: alphaPrimaryScope,
      input: {
        policy_kind: 'ANTI_PROFANITY',
        policy_locale: 'RU',
        resource_id: 'res-alpha-1',
        subject_id: 'subj-dev35-prof-ru',
        event_id: randId('evt-quoted'),
        message_text: '"плохослово_синтетик"',
        context_exempt: true,
        now_ms: 1797200004000,
      },
      idempotency_key: randId('idem'),
      expected_version: curVer,
    });
    assert(
      quotedRes.status === 200
        && quotedRes.json?.result?.state === 'NO_MATCH'
        && quotedRes.json?.result?.exemption_reason === 'QUOTED_CONTEXT_EXEMPT',
      `C03_QUOTED_EXEMPT mismatch: ${JSON.stringify(quotedRes.json)}`,
    );
    curVer = Math.max(1, Number(quotedRes.json.result.state_version || curVer));

    // EN policy `badword_synth` -> MATCH
    await ownerPage.selectOptionWhenPresent('[data-testid="detector-profanity-locale-select"]', 'EN');
    await ownerPage.waitForCondition(
      `(document.querySelector('[data-testid="detector-raw-token-preview"]')?.textContent || '').includes('badword_synth')`,
      'EN raw profanity token rendered',
      10_000,
    );
    await ownerPage.fillTextField('[data-testid="detector-subject-input"]', 'subj-dev35-prof-en');
    await ownerPage.fillTextField('[data-testid="detector-event-id-input"]', 'evt-dev35-prof-en-1');
    await ownerPage.fillTextField('[data-testid="detector-message-input"]', 'Message contains badword_synth here');
    await ownerPage.clickWhenEnabled('[data-testid="detector-evaluate-btn"]');
    await ownerPage.waitForCondition(
      `/MATCH/i.test(document.querySelector('[data-testid="detector-eval-result-badge"]')?.textContent || '')`,
      'EN profanity MATCH rendered',
      15_000,
    );

    await ownerPage.scrollBelowHeader('[data-testid="detector-raw-token-preview"]', { extraGap: 12 });
    await ownerPage.captureScreenshot('03_anti_profanity_review.png', 320, 320);
    console.log('DEV35_CRITERION_03=PASS');

    // C04: Anti-Flood Sliding Window (`m1..m6`, dup `m6`, edit ignored, identical-text `m7`, eviction at `t=10_000`, backward `409 CLOCK_UNSAFE`, privacy canary)
    setStep('C04_ANTI_FLOOD_SLIDING_WINDOW');
    const floodBaseMs = 1797200000000;
    const projC04Start = await ownerPage.browserContractCall(
      'CR-18.detectors.projection.v1',
      { request_id: randId('req'), scope: alphaScope, input: { resource_id: 'res-alpha-1' } },
      { includeCsrf: false },
    );
    curVer = Math.max(1, Number(projC04Start.json?.result?.state_version || curVer));

    // m1..m5 via API (counts 1..5, below threshold)
    for (let i = 1; i <= 5; i += 1) {
      const r = await ownerPage.browserContractCall('CR-18.flood.observe.v1', {
        request_id: randId('req-fl'),
        scope: alphaPrimaryScope,
        input: {
          resource_id: 'res-alpha-1',
          subject_id: 'subj-dev35-flood',
          provider_message_key: `m${i}`,
          message_text: RAW_FLOOD_PRIVACY_CANARY,
          is_edit: false,
          observed_at_ms: floodBaseMs + (i - 1) * 1000,
        },
        idempotency_key: randId('idem-fl'),
        expected_version: curVer,
      });
      assert(
        r.status === 200 && r.json?.result?.count === i && r.json?.result?.review_created === false,
        `C04_M${i} invalid: ${r.status} ${JSON.stringify(r.json)}`,
      );
      curVer = Math.max(1, Number(r.json.result.state_version || curVer));
    }

    // m6 at T0+5000 via UI -> crosses 5 -> 6, 1 review created
    await ownerPage.clickWhenEnabled('[data-testid="protection-refresh-btn"]');
    await ownerPage.waitProtectionSettled();
    await ownerPage.fillTextField('[data-testid="flood-subject-input"]', 'subj-dev35-flood');
    await ownerPage.fillTextField('[data-testid="flood-msg-key-input"]', 'm6');
    await ownerPage.fillTextField('[data-testid="flood-text-input"]', RAW_FLOOD_PRIVACY_CANARY);
    await ownerPage.fillTextField('[data-testid="flood-timestamp-input"]', String(floodBaseMs + 5000));
    await ownerPage.setCheckbox('[data-testid="flood-edit-checkbox"]', false);
    await ownerPage.clickWhenEnabled('[data-testid="flood-observe-btn"]');
    await ownerPage.waitForCondition(
      `(() => {
        const cnt = document.querySelector('[data-testid="flood-count-badge"]')?.textContent || '';
        return /6/.test(cnt);
      })()`,
      'flood count 6 rendered in UI',
      15_000,
    );

    const projAfterM6 = await ownerPage.browserContractCall(
      'CR-18.detectors.projection.v1',
      { request_id: randId('req'), scope: alphaScope, input: { resource_id: 'res-alpha-1' } },
      { includeCsrf: false },
    );
    curVer = Math.max(1, Number(projAfterM6.json?.result?.state_version || curVer));

    // Duplicate m6 -> dedup_hit=true, count stays 6, 0 new review
    const dupM6 = await ownerPage.browserContractCall('CR-18.flood.observe.v1', {
      request_id: randId('req-fl'),
      scope: alphaPrimaryScope,
      input: {
        resource_id: 'res-alpha-1',
        subject_id: 'subj-dev35-flood',
        provider_message_key: 'm6',
        message_text: RAW_FLOOD_PRIVACY_CANARY,
        is_edit: false,
        observed_at_ms: floodBaseMs + 5000,
      },
      idempotency_key: randId('idem-fl-dup'),
      expected_version: curVer,
    });
    assert(
      dupM6.status === 200 && dupM6.json?.result?.dedup_hit === true && dupM6.json?.result?.count === 6 && dupM6.json?.result?.review_created === false,
      `C04_DUP_M6 mismatch: ${JSON.stringify(dupM6.json)}`,
    );

    // is_edit=true -> EDIT_IGNORED, count stays 6
    const editRes = await ownerPage.browserContractCall('CR-18.flood.observe.v1', {
      request_id: randId('req-fl'),
      scope: alphaPrimaryScope,
      input: {
        resource_id: 'res-alpha-1',
        subject_id: 'subj-dev35-flood',
        provider_message_key: 'm6-edit',
        message_text: RAW_FLOOD_PRIVACY_CANARY,
        is_edit: true,
        observed_at_ms: floodBaseMs + 5500,
      },
      idempotency_key: randId('idem-fl-edit'),
      expected_version: curVer,
    });
    assert(
      editRes.status === 200 && editRes.json?.result?.fact_kind === 'EDIT_IGNORED' && editRes.json?.result?.count === 6 && editRes.json?.result?.review_created === false,
      `C04_EDIT_IGNORED mismatch: ${JSON.stringify(editRes.json)}`,
    );

    // Distinct m7 with identical text at T0+6000 -> count 7, 0 new review
    const m7Res = await ownerPage.browserContractCall('CR-18.flood.observe.v1', {
      request_id: randId('req-fl'),
      scope: alphaPrimaryScope,
      input: {
        resource_id: 'res-alpha-1',
        subject_id: 'subj-dev35-flood',
        provider_message_key: 'm7',
        message_text: RAW_FLOOD_PRIVACY_CANARY,
        is_edit: false,
        observed_at_ms: floodBaseMs + 6000,
      },
      idempotency_key: randId('idem-fl-m7'),
      expected_version: curVer,
    });
    assert(
      m7Res.status === 200
        && m7Res.json?.result?.count === 7
        && m7Res.json?.result?.fact_kind === 'FLOOD_THRESHOLD_EXCEEDED'
        && m7Res.json?.result?.review_created === false,
      `C04_M7 mismatch: ${JSON.stringify(m7Res.json)}`,
    );
    curVer = Math.max(1, Number(m7Res.json.result.state_version || curVer));

    // m8 at T0+10_000 -> evicts m1 (t=T0 <= T0+10_000-10_000), count stays 7 (not 8)
    const m8Res = await ownerPage.browserContractCall('CR-18.flood.observe.v1', {
      request_id: randId('req-fl'),
      scope: alphaPrimaryScope,
      input: {
        resource_id: 'res-alpha-1',
        subject_id: 'subj-dev35-flood',
        provider_message_key: 'm8',
        message_text: RAW_FLOOD_PRIVACY_CANARY,
        is_edit: false,
        observed_at_ms: floodBaseMs + 10000,
      },
      idempotency_key: randId('idem-fl-m8'),
      expected_version: curVer,
    });
    assert(
      m8Res.status === 200 && m8Res.json?.result?.count === 7,
      `C04_EVICT_M8 expected count=7, got ${JSON.stringify(m8Res.json)}`,
    );
    curVer = Math.max(1, Number(m8Res.json.result.state_version || curVer));

    // Backward timestamp -> 409 CLOCK_UNSAFE
    const backRes = await ownerPage.browserContractCall(
      'CR-18.flood.observe.v1',
      {
        request_id: randId('req-fl'),
        scope: alphaPrimaryScope,
        input: {
          resource_id: 'res-alpha-1',
          subject_id: 'subj-dev35-flood',
          provider_message_key: 'm9-backward',
          message_text: RAW_FLOOD_PRIVACY_CANARY,
          is_edit: false,
          observed_at_ms: floodBaseMs + 9000,
        },
        idempotency_key: randId('idem-fl-back'),
        expected_version: curVer,
      },
      { expectError: true },
    );
    assert(backRes.status === 409, `C04_CLOCK_UNSAFE expected 409, got ${backRes.status}`);

    // Verify privacy invariant in projection (SHA-256 hash only, 0 raw flood text)
    const projC04End = await ownerPage.browserContractCall(
      'CR-18.detectors.projection.v1',
      { request_id: randId('req'), scope: alphaScope, input: { resource_id: 'res-alpha-1' } },
      { includeCsrf: false },
    );
    assert(
      !JSON.stringify(projC04End.json).includes(RAW_FLOOD_PRIVACY_CANARY),
      'C04_PRIVACY raw flood text leaked in projection',
    );
    curVer = Math.max(1, Number(projC04End.json?.result?.state_version || curVer));

    await ownerPage.clickWhenEnabled('[data-testid="protection-refresh-btn"]');
    await ownerPage.waitProtectionSettled();
    await ownerPage.scrollBelowHeader('[data-testid="anti-flood-panel"]', { extraGap: 10 });
    await ownerPage.captureScreenshot('04_anti_flood_sliding_window.png', 320, 320);
    console.log('DEV35_CRITERION_04=PASS');

    // C05: Rolling 24h SuppressionState (`23:59Z` eligible -> `00:01Z` next day suppressed -> post-24h eligible again)
    setStep('C05_ROLLING_24H_SUPPRESSION');
    const t2359 = Date.UTC(2026, 11, 14, 23, 59, 0);
    const t0001 = Date.UTC(2026, 11, 15, 0, 1, 0);
    const tPost24h = Date.UTC(2026, 11, 16, 0, 0, 0);

    const runFloodBurst = async (prefix, endMs) => {
      let lastRes = null;
      for (let i = 1; i <= 6; i += 1) {
        const r = await ownerPage.browserContractCall('CR-18.flood.observe.v1', {
          request_id: randId('req-sup'),
          scope: alphaPrimaryScope,
          input: {
            resource_id: 'res-alpha-1',
            subject_id: 'subj-dev35-suppress',
            provider_message_key: `${prefix}-${i}`,
            message_text: RAW_FLOOD_PRIVACY_CANARY,
            is_edit: false,
            observed_at_ms: endMs - (6 - i) * 1000,
          },
          idempotency_key: randId('idem-sup'),
          expected_version: curVer,
        });
        assert(r.status === 200, `C05_${prefix}_${i} failed: ${r.status}`);
        curVer = Math.max(1, Number(r.json?.result?.state_version || curVer));
        lastRes = r.json.result;
      }
      return lastRes;
    };

    const burst1 = await runFloodBurst('b2359', t2359);
    assert(
      burst1.fact_kind === 'FLOOD_THRESHOLD_EXCEEDED'
        && burst1.notification_eligible === true
        && burst1.next_eligible_at_ms === t2359 + 86_400_000,
      `C05_2359_ELIGIBLE mismatch: ${JSON.stringify(burst1)}`,
    );

    const burst2 = await runFloodBurst('b0001', t0001);
    assert(
      burst2.fact_kind === 'FLOOD_THRESHOLD_EXCEEDED' && burst2.notification_eligible === false,
      `C05_0001_SUPPRESSED mismatch: ${JSON.stringify(burst2)}`,
    );

    const burst3 = await runFloodBurst('bpost24', tPost24h);
    assert(
      burst3.fact_kind === 'FLOOD_THRESHOLD_EXCEEDED' && burst3.notification_eligible === true,
      `C05_POST24H_ELIGIBLE mismatch: ${JSON.stringify(burst3)}`,
    );

    await ownerPage.clickWhenEnabled('[data-testid="protection-refresh-btn"]');
    await ownerPage.waitProtectionSettled();
    await ownerPage.waitForCondition(
      `(document.querySelector('[data-testid="flood-suppression-table"]')?.textContent || '').includes('subj-dev35-suppress')`,
      'suppression table shows subj-dev35-suppress',
      15_000,
    );
    await ownerPage.scrollBelowHeader('[data-testid="flood-suppression-table"]', { extraGap: 12 });
    await ownerPage.captureScreenshot('05_rolling_24h_suppression.png', 320, 320);
    console.log('DEV35_CRITERION_05=PASS');

    // C06: Newcomer / Raid Protection (missing Step-Up 403, UI start 12:00Z 900s, newcomer join -> REVIEW, dup join, unknown history, 12:15Z -> MODE_EXPIRED, Step-Up proof replay 409, UI stop)
    setStep('C06_NO_SU');
    const t1200 = Date.UTC(2026, 11, 14, 12, 0, 0);
    const t1201 = Date.UTC(2026, 11, 14, 12, 1, 0);
    const t1202 = Date.UTC(2026, 11, 14, 12, 2, 0);
    const t1203 = Date.UTC(2026, 11, 14, 12, 3, 0);
    const t1215 = Date.UTC(2026, 11, 14, 12, 15, 0);
    const t1300 = Date.UTC(2026, 11, 14, 13, 0, 0);

    // Missing Step-Up -> 403
    const noSuStart = await ownerPage.browserContractCall(
      'CR-18.protection.start.v1',
      {
        request_id: randId('req-ps'),
        scope: alphaPrimaryScope,
        input: { resource_id: 'res-alpha-1', duration_seconds: 900, reason_code: 'MANUAL_RAID', activated_at_ms: t1200 },
        idempotency_key: randId('idem-ps'),
        expected_version: curVer,
      },
      { expectError: true },
    );
    assert(noSuStart.status === 403, `C06_MISSING_STEPUP expected 403, got ${noSuStart.status}`);

    // Start protection at 12:00Z for 900s via UI Step-Up
    setStep('C06_UI_START');
    await ownerPage.fillTextField('[data-testid="protection-duration-input"]', '900');
    await ownerPage.selectOptionWhenPresent('[data-testid="protection-reason-select"]', 'MANUAL_RAID');
    await ownerPage.fillTextField('[data-testid="protection-time-input"]', String(t1200));
    await ownerPage.clickWhenEnabled('[data-testid="protection-stepup-btn"]');
    await ownerPage.clickWhenEnabled('[data-testid="protection-start-btn"]');
    await ownerPage.waitForCondition(
      `/ACTIVE|Активен/i.test(document.querySelector('[data-testid="protection-mode-badge"]')?.textContent || '')`,
      'protection mode ACTIVE rendered',
      15_000,
    );

    const projActive = await ownerPage.browserContractCall(
      'CR-18.detectors.projection.v1',
      { request_id: randId('req'), scope: alphaScope, input: { resource_id: 'res-alpha-1', now_ms: t1200 } },
      { includeCsrf: false },
    );
    assert(
      projActive.json?.result?.protection_mode?.state === 'ACTIVE'
        && projActive.json?.result?.protection_mode?.expires_at_ms === t1215,
      `C06_ACTIVE_EXPIRY mismatch: ${JSON.stringify(projActive.json?.result?.protection_mode)}`,
    );
    expiredModeId = projActive.json.result.protection_mode.mode_id;
    curVer = Math.max(1, Number(projActive.json.result.state_version || curVer));

    // Observe younger verified newcomer join via UI -> NEWCOMER_PROTECTION_REVIEW (review only)
    setStep('C06_UI_JOIN');
    await ownerPage.fillTextField('[data-testid="protection-join-subject-input"]', 'subj-dev35-newcomer');
    await ownerPage.fillTextField('[data-testid="protection-join-key-input"]', 'join-dev35-1');
    await ownerPage.setCheckbox('[data-testid="protection-history-known-checkbox"]', true);
    await ownerPage.fillTextField('[data-testid="protection-join-time-input"]', String(t1201));
    await ownerPage.fillTextField('[data-testid="protection-now-input"]', String(t1202));
    await ownerPage.clickWhenEnabled('[data-testid="protection-observe-join-btn"]');
    await ownerPage.waitForCondition(
      `/NEWCOMER_PROTECTION_REVIEW|новичка|Newcomer/i.test(document.querySelector('[data-testid="protection-join-outcome-badge"]')?.textContent || '')`,
      'NEWCOMER_PROTECTION_REVIEW rendered',
      15_000,
    );

    const projAfterJoin = await ownerPage.browserContractCall(
      'CR-18.detectors.projection.v1',
      { request_id: randId('req'), scope: alphaScope, input: { resource_id: 'res-alpha-1', now_ms: t1202 } },
      { includeCsrf: false },
    );
    curVer = Math.max(1, Number(projAfterJoin.json?.result?.state_version || curVer));
    const newcEp = (projAfterJoin.json?.result?.newcomer_episodes || []).find((e) => e.subject_id === 'subj-dev35-newcomer');
    const protSupp = (projAfterJoin.json?.result?.suppression_states || []).find(
      (s) => s.subject_id === 'subj-dev35-newcomer' && s.notice_kind === 'PROTECTION',
    );
    assert(Boolean(newcEp && newcEp.newcomer_until_ms === t1201 + 86_400_000), `C06_NEWCOMER_EP invalid: ${JSON.stringify(newcEp)}`);
    assert(Boolean(protSupp), 'C06_PROTECTION_SUPPRESSION missing');

    // Duplicate join key -> DUPLICATE_JOIN_DEDUP (no extension, 0 extra review)
    setStep('C06_DUP_UNK_EXP');
    const dupJoin = await ownerPage.browserContractCall('CR-18.protection.observe_join.v1', {
      request_id: randId('req-dj'),
      scope: alphaPrimaryScope,
      input: {
        resource_id: 'res-alpha-1',
        subject_id: 'subj-dev35-newcomer',
        provider_join_event_key: 'join-dev35-1',
        history_known: true,
        observed_join_at_ms: t1202,
        now_ms: t1203,
      },
      idempotency_key: randId('idem-dj'),
      expected_version: curVer,
    });
    assert(
      dupJoin.status === 200
        && dupJoin.json?.result?.outcome === 'DUPLICATE_JOIN_DEDUP'
        && dupJoin.json?.result?.review_created === false
        && dupJoin.json?.result?.newcomer_until_ms === t1201 + 86_400_000,
      `C06_DUP_JOIN mismatch: ${JSON.stringify(dupJoin.json)}`,
    );

    // Unknown history -> UNKNOWN_HISTORY (0 reviews)
    const unkJoin = await ownerPage.browserContractCall('CR-18.protection.observe_join.v1', {
      request_id: randId('req-uj'),
      scope: alphaPrimaryScope,
      input: {
        resource_id: 'res-alpha-1',
        subject_id: 'subj-dev35-unknown',
        provider_join_event_key: 'join-dev35-unk',
        history_known: false,
        observed_join_at_ms: null,
        now_ms: t1203,
      },
      idempotency_key: randId('idem-uj'),
      expected_version: curVer,
    });
    assert(
      unkJoin.status === 200
        && unkJoin.json?.result?.outcome === 'UNKNOWN_HISTORY'
        && unkJoin.json?.result?.review_created === false,
      `C06_UNKNOWN_HISTORY mismatch: ${JSON.stringify(unkJoin.json)}`,
    );
    curVer = Math.max(1, Number(unkJoin.json?.result?.state_version || curVer));

    // Exact exclusive expiry boundary 12:15:00Z -> MODE_EXPIRED
    const expJoin = await ownerPage.browserContractCall('CR-18.protection.observe_join.v1', {
      request_id: randId('req-ej'),
      scope: alphaPrimaryScope,
      input: {
        resource_id: 'res-alpha-1',
        subject_id: 'subj-dev35-late',
        provider_join_event_key: 'join-dev35-late',
        history_known: true,
        observed_join_at_ms: t1215 - 1000,
        now_ms: t1215,
      },
      idempotency_key: randId('idem-ej'),
      expected_version: curVer,
    });
    assert(
      expJoin.status === 200
        && expJoin.json?.result?.outcome === 'MODE_EXPIRED'
        && expJoin.json?.result?.mode_state === 'EXPIRED'
        && expJoin.json?.result?.review_created === false,
      `C06_MODE_EXPIRED mismatch: ${JSON.stringify(expJoin.json)}`,
    );
    curVer = Math.max(1, Number(expJoin.json?.result?.state_version || curVer));

    // Start second mode via API with minted Step-Up proof, then replay consumed proof -> 409, then stop via UI
    setStep('C06_START2_REPLAY');
    const startProof2 = await ownerPage.mintStepUpProof('proj-alpha', 'CR-18.protection.start.v1', 'res-alpha-1');
    const start2Res = await ownerPage.browserContractCall('CR-18.protection.start.v1', {
      request_id: randId('req-ps2'),
      scope: alphaPrimaryScope,
      input: { resource_id: 'res-alpha-1', duration_seconds: 600, reason_code: 'NEWCOMER_REVIEW', activated_at_ms: t1300 },
      idempotency_key: randId('idem-ps2'),
      expected_version: curVer,
      security_references: { proof_id: startProof2 },
    });
    assert(start2Res.status === 200 && start2Res.json?.result?.state === 'ACTIVE', `C06_START2 failed: ${start2Res.status}`);
    stoppedModeId = start2Res.json.result.mode_id;
    curVer = Math.max(1, Number(start2Res.json.result.state_version || curVer));

    // Replay consumed proof -> 409
    const replayRes = await ownerPage.browserContractCall(
      'CR-18.protection.start.v1',
      {
        request_id: randId('req-psr'),
        scope: alphaPrimaryScope,
        input: { resource_id: 'res-alpha-1', duration_seconds: 600, reason_code: 'NEWCOMER_REVIEW', activated_at_ms: t1300 + 60_000 },
        idempotency_key: randId('idem-psr'),
        expected_version: curVer,
        security_references: { proof_id: startProof2 },
      },
      { expectError: true },
    );
    assert(replayRes.status === 409, `C06_PROOF_REPLAY expected 409, got ${replayRes.status}`);

    // Refresh UI and stop second mode cleanly via Step-Up UI
    setStep('C06_UI_STOP');
    await ownerPage.clickWhenEnabled('[data-testid="protection-refresh-btn"]');
    await ownerPage.waitProtectionSettled();
    await ownerPage.fillTextField('[data-testid="protection-time-input"]', String(t1300 + 60_000));
    await ownerPage.clickWhenEnabled('[data-testid="protection-stepup-btn"]');
    await ownerPage.clickWhenEnabled('[data-testid="protection-stop-btn"]');
    await ownerPage.waitForCondition(
      `/STOPPED|Остановлен/i.test(document.querySelector('[data-testid="protection-mode-badge"]')?.textContent || '')`,
      'protection mode STOPPED rendered',
      15_000,
    );

    await ownerPage.scrollBelowHeader('[data-testid="newcomer-raid-panel"]', { extraGap: 10 });
    await ownerPage.captureScreenshot('06_newcomer_raid_protection.png', 320, 320);
    await ownerPage.assertCleanRuntime('C01_06_OWNER');
    await ownerPage.assertNoSecretLeaks('C01_06_OWNER');
    console.log('DEV35_CRITERION_06=PASS');
  } finally {
    await ownerPage.close();
  }

  fs.mkdirSync(path.dirname(opts.stateFile), { recursive: true });
  fs.writeFileSync(
    opts.stateFile,
    JSON.stringify({ spamReviewId, expiredModeId, stoppedModeId, capturedHashes }),
    { mode: 0o600 },
  );
}

// ============================================================================
// Phase 2: Core Instance #2 on Fresh Port After SIGTERM Restart (C07..C10 + PNGs 07..10)
// ============================================================================

async function runPhase2(browser, opts) {
  setStep('C07_POST_RESTART_PROTECTION');
  assert(fs.existsSync(opts.stateFile), 'Phase 2 requires state file from Phase 1');
  const persisted = JSON.parse(fs.readFileSync(opts.stateFile, 'utf8'));
  const alphaScope = { kind: 'TENANT', tenant_id: 'proj-alpha' };
  const capturedHashes = { ...(persisted.capturedHashes || {}) };

  const ownerPage = await browser.newIsolatedPage(opts.baseUrl, opts.screenshotDir, { width: 390, height: 844 }, capturedHashes);
  try {
    await ownerPage.loginPersona('owner', 'home-owner');
    await ownerPage.clickWhenEnabled('[data-testid="nav-protection"]');
    await ownerPage.waitProtectionSettled();

    // Verify durable PostgreSQL state across restart via projection API
    const projPost = await ownerPage.browserContractCall(
      'CR-18.detectors.projection.v1',
      { request_id: randId('req'), scope: alphaScope, input: { resource_id: 'res-alpha-1' } },
      { includeCsrf: false },
    );
    const pRes = projPost.json?.result;
    assert(
      projPost.status === 200
        && Array.isArray(pRes?.review_items)
        && pRes.review_items.length >= 4
        && Array.isArray(pRes?.flood_windows)
        && pRes.flood_windows.length >= 2
        && Array.isArray(pRes?.suppression_states)
        && pRes.suppression_states.some((s) => s.notice_kind === 'FLOOD')
        && pRes.suppression_states.some((s) => s.notice_kind === 'PROTECTION')
        && Array.isArray(pRes?.protection_history)
        && pRes.protection_history.some((m) => m.state === 'EXPIRED')
        && pRes.protection_history.some((m) => m.state === 'STOPPED')
        && Array.isArray(pRes?.audit_log)
        && pRes.audit_log.length >= 5
        && !JSON.stringify(pRes).includes(RAW_FLOOD_PRIVACY_CANARY),
      `C07_POST_RESTART mismatch: reviews=${pRes?.review_items?.length} windows=${pRes?.flood_windows?.length} history=${pRes?.protection_history?.length}`,
    );

    await ownerPage.waitForSelector('[data-testid="protection-audit-log"]', 12_000);
    await ownerPage.scrollBelowHeader('[data-testid="protection-audit-log"]', { extraGap: 12 });
    await ownerPage.captureScreenshot('07_post_restart_protection.png', 320, 320);
    console.log('DEV35_CRITERION_07=PASS');

    // C08: Exact 320x640 Mobile Layout, Zero Horizontal Overflow & >= 44px Touch Targets
    setStep('C08_MOBILE_320PX');
    await ownerPage.setViewport(320, 640);
    await sleep(160);
    await ownerPage.assertNoHorizontalOverflow('C08_320PX', true);
    await ownerPage.evalJs(`window.scrollTo(0, 0)`);
    await sleep(120);
    await ownerPage.captureScreenshot('08_mobile_320px.png', 320, 320, 320);
    console.log('DEV35_CRITERION_08=PASS');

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
    await ownerPage.captureScreenshot('09_desktop_protection.png', 1200, 600);

    ownerPage.allowExpectedNetworkErrors = true;
    try {
      await ownerPage.send('Network.emulateNetworkConditions', { offline: true, latency: 0, downloadThroughput: 0, uploadThroughput: 0 });
      await ownerPage.clickWhenEnabled('[data-testid="protection-refresh-btn"]');
      await ownerPage.waitForSelector('[data-testid="protection-offline-banner"]', 12_000);
    } finally {
      await ownerPage.send('Network.emulateNetworkConditions', { offline: false, latency: 0, downloadThroughput: -1, uploadThroughput: -1 });
      ownerPage.allowExpectedNetworkErrors = false;
    }
    await ownerPage.clickWhenEnabled('[data-testid="protection-refresh-btn"]');
    await ownerPage.waitProtectionSettled();
    console.log('DEV35_CRITERION_09=PASS');

    // C10: Pure English Locale with EN profanity policy active (0 Cyrillic in protection-view AND header/nav, 0 raw i18n keys) + Matrix JSON
    setStep('C10_ENGLISH_AND_MATRIX');
    await ownerPage.setViewport(390, 844);
    await sleep(140);
    await ownerPage.selectOptionWhenPresent('[data-testid="detector-profanity-locale-select"]', 'EN');
    await ownerPage.clickWhenEnabled('[data-testid="lang-quick-toggle"]');
    await ownerPage.waitForCondition(
      `(() => {
        const b = document.querySelector('[data-testid="lang-quick-toggle"]');
        const viewTxt = document.querySelector('[data-testid="protection-view"]')?.innerText || '';
        const headerTxt = document.querySelector('header')?.innerText || '';
        return Boolean(b && !b.disabled && viewTxt.length > 40 && !/[А-Яа-яЁё]/.test(viewTxt) && !/[А-Яа-яЁё]/.test(headerTxt));
      })()`,
      'EN protection view & header settled with 0 Cyrillic',
      15_000,
    );
    const enView = await ownerPage.evalJs(`document.querySelector('[data-testid="protection-view"]')?.innerText || ''`);
    const enHeader = await ownerPage.evalJs(`document.querySelector('header')?.innerText || ''`);
    const enViewNoContracts = enView.replace(/CR-\d+\.[a-z0-9_.-]+\.v\d+/gi, '');
    assert(!/[А-Яа-яЁё]/.test(enView), 'C10_EN_CYRILLIC leaked in protection-view');
    assert(!/[А-Яа-яЁё]/.test(enHeader), 'C10_EN_CYRILLIC leaked in header/nav');
    assert(!/\b(detectors|protection|i18n)\.[a-z]+\.[a-z]+/i.test(enViewNoContracts), 'C10_EN_RAW_KEY leaked in protection-view');
    await ownerPage.evalJs(`window.scrollTo(0, 0)`);
    await sleep(120);
    await ownerPage.captureScreenshot('10_english_protection.png', 320, 320);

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
      'FC-MOD-ANTI-SPAM': 'PASS',
      'FC-MOD-ANTI-PROFANITY': 'PASS',
      'FC-MOD-ANTI-FLOOD': 'PASS',
      'FC-MOD-NEWCOMER-RAID': 'PASS',
    },
    anti_spam_exception_verified: true,
    anti_profanity_locale_isolated: true,
    anti_flood_sliding_verified: true,
    rolling_24h_suppression_verified: true,
    newcomer_raid_expiry_verified: true,
    restart_persisted: true,
    scenarios_count: 10,
    matrix: {
      c01_protection_workspace_nonclaim_and_rbac: 'PASS',
      c02_anti_spam_match_exceptions_false_positive_cas_409: 'PASS',
      c03_anti_profanity_ru_en_locale_isolation_and_quoted_exempt: 'PASS',
      c04_anti_flood_sliding_window_dedup_edit_clock_unsafe_privacy: 'PASS',
      c05_rolling_24h_suppression_midnight_crossing: 'PASS',
      c06_newcomer_raid_stepup_expiry_dedup_unknown_replay_409: 'PASS',
      c07_post_restart_pg_durability_and_audit_log: 'PASS',
      c08_mobile_320px_zero_overflow_touch_targets: 'PASS',
      c09_desktop_1280px_tab_focus_and_offline_banner: 'PASS',
      c10_english_locale_clean_runtime_and_10_pngs: 'PASS',
    },
  };
  console.log(`DEV35_DETECTORS_MATRIX_JSON=${JSON.stringify(matrixPayload)}`);
  console.log('DEV35_CRITERION_10=PASS');
  console.log('TELEGRAM_LIVE_GUI_NOT_RUN=true');
}

async function main() {
  const opts = parseArgs(process.argv);
  const _adapterToken = readAdapterToken(opts.adapterSecretFile);
  const chromePath = findChromeBinary(opts.chromeBin);
  const debugPort = await allocateLoopbackPort();
  const userDataDir = path.join(
    path.dirname(opts.stateFile),
    `chrome-profile-dev35-p${opts.phase}-${crypto.randomBytes(4).toString('hex')}`,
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
  console.error(`DEV35_BROWSER_FAIL: ${currentStepTag}: ${msg}`);
  process.exit(1);
});
