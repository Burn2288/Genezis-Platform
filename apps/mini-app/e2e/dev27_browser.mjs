#!/usr/bin/env node
/**
 * DEV-27 Stream 9: Pure Node.js 22.14.0 ESM Headless Chromium CDP E2E Harness.
 *
 * ZERO external npm dependencies (uses only node:* built-ins + native WebSocket/fetch).
 * Drives real headless Chromium against live `genezis-core serve --mode all` over
 * loopback HTTP across two phases split by a real `genezis-core` SIGTERM restart:
 *   - Phase 1: C01..C07, C08 Part 1 (Scenarios A, B, C, D1) + PNGs 01..14, 17
 *   - Phase 2 (after real Core SIGTERM restart): C08 Part 2 durability in Chromium,
 *     C09 (Authority, Privacy & Storage Boundaries), C10 (320px/1280px/EN/A11y/Offline)
 *     + PNGs 15, 16, 18
 *
 * Security / stdout hygiene:
 * - NEVER prints raw tokens (DEV14_TEST:/DEV26_TEST:/DEV27_TEST:/digits:secret),
 *   cookies, CSRF tokens, adapter secrets, DSNs, private keys, or email PII.
 * - Safe ASCII markers only:
 *     DEV27_BROWSER_VERSIONS node=... chrome=...
 *     DEV27_SCREENSHOT <name> bytes=<N> dims=<W>x<H> sha256=<HEX>
 *     DEV27_CRITERION_01=PASS .. DEV27_CRITERION_10=PASS
 *     TELEGRAM_LIVE_GUI_NOT_RUN=true
 */

import { spawn, spawnSync } from 'node:child_process';
import crypto from 'node:crypto';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';

const REQUIRED_SCREENSHOTS = [
  { name: '01_community_home_mobile.png', minW: 320, minH: 320 },
  { name: '02_community_rules_mobile.png', minW: 320, minH: 320 },
  { name: '03_form_editor_ru.png', minW: 320, minH: 320 },
  { name: '04_form_editor_en.png', minW: 320, minH: 320 },
  { name: '05_form_draft_saved.png', minW: 320, minH: 320 },
  { name: '06_form_preview.png', minW: 320, minH: 320 },
  { name: '07_form_publish_confirmation.png', minW: 320, minH: 320 },
  { name: '08_form_versions.png', minW: 320, minH: 320 },
  { name: '09_onboarding_start.png', minW: 320, minH: 320 },
  { name: '10_onboarding_source_choice.png', minW: 320, minH: 320 },
  { name: '11_onboarding_other_input.png', minW: 320, minH: 320 },
  { name: '12_onboarding_rules_acceptance.png', minW: 320, minH: 320 },
  { name: '13_onboarding_draft_resumed.png', minW: 320, minH: 320 },
  { name: '14_onboarding_submitted.png', minW: 320, minH: 320 },
  { name: '15_mobile_320px.png', minW: 320, minH: 320 },
  { name: '16_desktop_responsive.png', minW: 1200, minH: 600 },
  { name: '17_onboarding_validation_error.png', minW: 320, minH: 320 },
  { name: '18_onboarding_english.png', minW: 320, minH: 320 },
];

const PNG_MAGIC = Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]);
const OTHER_ANSWER_TEXT = 'Recommended by a community engineering lead';
let currentStepTag = 'C01_INIT';

function setStep(tag) {
  currentStepTag = tag;
}

function parseArgs(argv) {
  const opts = {
    phase: null,
    baseUrl: null,
    adapterSecretFile: null,
    screenshotDir: null,
    stateFile: null,
    chromeBin:
      process.env.DEV27_CHROME_BIN ||
      process.env.DEV26_CHROME_BIN ||
      process.env.DEV25_CHROME_BIN ||
      null,
  };
  for (let i = 0; i < argv.length; i += 1) {
    const arg = argv[i];
    const next = argv[i + 1];
    if (arg === '--phase' && next) {
      opts.phase = Number.parseInt(next, 10);
      i += 1;
    } else if (arg === '--base-url' && next) {
      opts.baseUrl = next.replace(/\/+$/, '');
      i += 1;
    } else if (arg === '--adapter-secret-file' && next) {
      opts.adapterSecretFile = next;
      i += 1;
    } else if (arg === '--screenshot-dir' && next) {
      opts.screenshotDir = next;
      i += 1;
    } else if (arg === '--state-file' && next) {
      opts.stateFile = next;
      i += 1;
    } else if (arg === '--chrome-bin' && next) {
      opts.chromeBin = next;
      i += 1;
    } else {
      throw new Error(`Unsupported CLI argument: ${arg}`);
    }
  }
  if (opts.phase !== 1 && opts.phase !== 2) {
    throw new Error('--phase must be 1 or 2');
  }
  if (!opts.baseUrl || !opts.adapterSecretFile || !opts.screenshotDir || !opts.stateFile) {
    throw new Error('--base-url, --adapter-secret-file, --screenshot-dir, --state-file are required');
  }
  return opts;
}

function assert(cond, msg) {
  if (!cond) {
    const prefixed = /^C\d{2}(?:_[A-Z0-9_]+)?\b/.test(msg) ? msg : `${currentStepTag} ${msg}`;
    throw new Error(`ASSERTION_FAILED: ${prefixed}`);
  }
}

function sleep(ms) {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

function randId(prefix) {
  return `${prefix}-${crypto.randomBytes(8).toString('hex')}`;
}

function resolveChromeBin(explicitBin) {
  const candidates = [];
  if (explicitBin && explicitBin.trim()) {
    candidates.push(explicitBin.trim());
  }
  candidates.push('google-chrome', 'google-chrome-stable', 'chromium', 'chromium-browser');
  for (const cand of candidates) {
    if (cand.includes('/') || cand.includes('\\')) {
      if (fs.existsSync(cand)) {
        return cand;
      }
      continue;
    }
    const probe = spawnSync('which', [cand], { encoding: 'utf8' });
    if (probe.status === 0 && probe.stdout && probe.stdout.trim()) {
      return probe.stdout.trim().split('\n')[0].trim();
    }
  }
  throw new Error('No Chromium/Chrome executable found');
}

function verifyPngBuffer(buf, label, minW = 320, minH = 320) {
  assert(Buffer.isBuffer(buf) && buf.length > 64, `${label}: PNG buffer too small`);
  assert(buf.subarray(0, 8).equals(PNG_MAGIC), `${label}: invalid PNG magic`);
  assert(buf.subarray(12, 16).toString('ascii') === 'IHDR', `${label}: missing IHDR`);
  const width = buf.readUInt32BE(16);
  const height = buf.readUInt32BE(20);
  assert(
    width >= minW && height >= minH && width <= 4096 && height <= 4096,
    `${label}: PNG dims ${width}x${height} out of bounds [${minW}x${minH}..4096x4096]`,
  );
  const sha256 = crypto.createHash('sha256').update(buf).digest('hex');
  return { bytes: buf.length, width, height, sha256 };
}

async function httpJson(url, { method = 'POST', headers = {}, body = undefined } = {}) {
  const res = await fetch(url, {
    method,
    headers,
    body: body === undefined ? undefined : typeof body === 'string' ? body : JSON.stringify(body),
  });
  const text = await res.text();
  let json = null;
  try {
    json = JSON.parse(text);
  } catch {
    json = null;
  }
  return { status: res.status, headers: res.headers, text, json };
}

class CdpBrowser {
  constructor(proc, ws, userDataDir, browserVersion) {
    this.proc = proc;
    this.ws = ws;
    this.userDataDir = userDataDir;
    this.browserVersion = browserVersion;
    this.nextId = 1;
    this.pending = new Map();
    this.sessionListeners = new Map();
    this.closed = false;

    ws.addEventListener('message', (event) => {
      let msg;
      try {
        msg = JSON.parse(String(event.data));
      } catch {
        return;
      }
      if (typeof msg.id === 'number') {
        const entry = this.pending.get(msg.id);
        if (entry) {
          this.pending.delete(msg.id);
          if (msg.error) {
            entry.reject(new Error(`CDP error (${entry.method}): ${msg.error.code} ${msg.error.message}`));
          } else {
            entry.resolve(msg.result ?? {});
          }
        }
        return;
      }
      if (typeof msg.method === 'string' && msg.sessionId) {
        const map = this.sessionListeners.get(msg.sessionId);
        if (map) {
          const set = map.get(msg.method);
          if (set) {
            for (const fn of [...set]) {
              try {
                fn(msg.params ?? {});
              } catch {
                // Listeners handle own errors.
              }
            }
          }
        }
      }
    });

    ws.addEventListener('close', () => {
      this.closed = true;
      for (const [, entry] of this.pending) {
        entry.reject(new Error(`CDP closed waiting for ${entry.method}`));
      }
      this.pending.clear();
    });
  }

  static async launch(chromeBin) {
    const userDataDir = fs.mkdtempSync(path.join(os.tmpdir(), 'dev27-chrome-profile-'));
    const args = [
      '--headless=new',
      '--no-sandbox',
      '--disable-gpu',
      '--disable-dev-shm-usage',
      '--disable-background-networking',
      '--disable-extensions',
      '--disable-sync',
      '--metrics-recording-only',
      '--no-first-run',
      '--no-default-browser-check',
      '--mute-audio',
      '--remote-debugging-port=0',
      `--user-data-dir=${userDataDir}`,
      'about:blank',
    ];
    const proc = spawn(chromeBin, args, {
      stdio: ['ignore', 'ignore', 'pipe'],
      env: { ...process.env, LANG: 'en_US.UTF-8' },
    });

    let stderrBuf = '';
    const wsUrl = await new Promise((resolve, reject) => {
      const timer = setTimeout(() => reject(new Error('Chromium DevTools startup timeout')), 25_000);
      const onData = (chunk) => {
        stderrBuf += chunk.toString('utf8');
        const m = stderrBuf.match(/DevTools listening on (ws:\/\/[^\s]+)/);
        if (m) {
          clearTimeout(timer);
          proc.stderr.off('data', onData);
          resolve(m[1]);
        }
      };
      proc.stderr.on('data', onData);
      proc.once('exit', (code, sig) => {
        clearTimeout(timer);
        reject(new Error(`Chromium exited early (code=${code}, sig=${sig})`));
      });
      proc.once('error', (err) => {
        clearTimeout(timer);
        reject(err);
      });
    });

    const parsedWs = new URL(wsUrl);
    const verResp = await fetch(`http://${parsedWs.host}/json/version`);
    const verJson = verResp.ok ? await verResp.json() : {};
    const browserVersion =
      typeof verJson.Browser === 'string'
        ? verJson.Browser.replace(/\s+/g, '_')
        : 'Chromium_unknown';

    const ws = new WebSocket(wsUrl);
    await new Promise((resolve, reject) => {
      const timer = setTimeout(() => reject(new Error('CDP WebSocket open timeout')), 15_000);
      ws.addEventListener('open', () => {
        clearTimeout(timer);
        resolve();
      });
      ws.addEventListener('error', (ev) => {
        clearTimeout(timer);
        reject(new Error(`CDP WebSocket error: ${ev?.message || 'connect failed'}`));
      });
    });

    return new CdpBrowser(proc, ws, userDataDir, browserVersion);
  }

  send(method, params = {}, sessionId = null, timeoutMs = 20_000) {
    if (this.closed) {
      return Promise.reject(new Error(`CDP closed before ${method}`));
    }
    const id = this.nextId++;
    const payload = { id, method, params };
    if (sessionId) {
      payload.sessionId = sessionId;
    }
    return new Promise((resolve, reject) => {
      const timer = setTimeout(() => {
        this.pending.delete(id);
        reject(new Error(`CDP timeout (${timeoutMs}ms): ${method}`));
      }, timeoutMs);
      this.pending.set(id, {
        method,
        resolve: (val) => {
          clearTimeout(timer);
          resolve(val);
        },
        reject: (err) => {
          clearTimeout(timer);
          reject(err);
        },
      });
      this.ws.send(JSON.stringify(payload));
    });
  }

  onSessionEvent(sessionId, method, handler) {
    let map = this.sessionListeners.get(sessionId);
    if (!map) {
      map = new Map();
      this.sessionListeners.set(sessionId, map);
    }
    let set = map.get(method);
    if (!set) {
      set = new Set();
      map.set(method, set);
    }
    set.add(handler);
    return () => set.delete(handler);
  }

  async newIsolatedPage(baseUrl, screenshotDir, { width = 390, height = 844 } = {}) {
    const { browserContextId } = await this.send('Target.createBrowserContext', {
      disposeOnDetach: true,
    });
    const { targetId } = await this.send('Target.createTarget', {
      url: 'about:blank',
      browserContextId,
    });
    const { sessionId } = await this.send('Target.attachToTarget', {
      targetId,
      flatten: true,
    });
    const page = new CdpPage(this, browserContextId, targetId, sessionId, baseUrl, screenshotDir);
    await page.init(width, height);
    return page;
  }

  async close() {
    try {
      if (!this.closed && this.ws.readyState === WebSocket.OPEN) {
        await this.send('Browser.close', {}, null, 3000).catch(() => {});
      }
    } catch {
      // Ignore close race.
    }
    try {
      this.ws.close();
    } catch {
      // Ignore.
    }
    if (this.proc && this.proc.exitCode === null) {
      this.proc.kill('SIGTERM');
      const deadline = Date.now() + 4000;
      while (this.proc.exitCode === null && Date.now() < deadline) {
        await sleep(50);
      }
      if (this.proc.exitCode === null) {
        this.proc.kill('SIGKILL');
      }
    }
    try {
      fs.rmSync(this.userDataDir, { recursive: true, force: true });
    } catch {
      // Best-effort cleanup.
    }
  }
}

class CdpPage {
  constructor(browser, browserContextId, targetId, sessionId, baseUrl, screenshotDir) {
    this.browser = browser;
    this.browserContextId = browserContextId;
    this.targetId = targetId;
    this.sessionId = sessionId;
    this.baseUrl = baseUrl;
    this.screenshotDir = screenshotDir;
    this.consoleErrors = [];
    this.pageExceptions = [];
    this.externalOrigins = [];
    this.failedAssets = [];
    this.allowExpectedNetworkErrors = false;
    this.unsubs = [];
  }

  send(method, params = {}, timeoutMs = 20_000) {
    return this.browser.send(method, params, this.sessionId, timeoutMs);
  }

  on(method, handler) {
    const off = this.browser.onSessionEvent(this.sessionId, method, handler);
    this.unsubs.push(off);
    return off;
  }

  async init(width, height) {
    await this.send('Page.enable');
    await this.send('Runtime.enable');
    await this.send('Network.enable');
    await this.send('DOM.enable');
    await this.setViewport(width, height);

    this.on('Runtime.consoleAPICalled', (params) => {
      if (params.type === 'error' && !this.allowExpectedNetworkErrors) {
        const text = (params.args || [])
          .map((a) => (typeof a.value === 'string' ? a.value : a.description || a.type))
          .join(' ')
          .slice(0, 140);
        this.consoleErrors.push(text);
      }
    });
    this.on('Runtime.exceptionThrown', (params) => {
      const desc =
        params.exceptionDetails?.exception?.description ||
        params.exceptionDetails?.text ||
        'uncaught exception';
      this.pageExceptions.push(String(desc).slice(0, 180));
    });
    this.on('Network.requestWillBeSent', (params) => {
      const url = params.request?.url || '';
      if (
        url &&
        !url.startsWith(this.baseUrl) &&
        !url.startsWith('about:') &&
        !url.startsWith('data:') &&
        !url.startsWith('blob:')
      ) {
        this.externalOrigins.push(url.slice(0, 120));
      }
    });
    this.on('Network.responseReceived', (params) => {
      const url = params.response?.url || '';
      const status = params.response?.status || 0;
      if (
        !this.allowExpectedNetworkErrors &&
        status >= 400 &&
        (url.includes('/app/assets/') || url.includes('/app/vendor/'))
      ) {
        this.failedAssets.push(`${status} ${url}`);
      }
    });
  }

  async setViewport(width, height) {
    await this.send('Emulation.setDeviceMetricsOverride', {
      width,
      height,
      deviceScaleFactor: 1,
      mobile: width < 768,
    });
  }

  async evalJs(expression) {
    const res = await this.send('Runtime.evaluate', {
      expression,
      awaitPromise: true,
      returnByValue: true,
    });
    if (res.exceptionDetails) {
      const msg =
        res.exceptionDetails.exception?.description ||
        res.exceptionDetails.text ||
        'JS eval error';
      throw new Error(`${currentStepTag} evalJs failed: ${msg}`);
    }
    return res.result ? res.result.value : undefined;
  }

  async navigate(urlPath) {
    const targetUrl = urlPath.startsWith('http') ? urlPath : `${this.baseUrl}${urlPath}`;
    await this.send('Page.navigate', { url: targetUrl });
    await this.waitForCondition(
      `document.readyState === 'complete' && Boolean(document.querySelector('#root')) && document.querySelector('#root').childElementCount > 0`,
      `mount(${urlPath})`,
      18_000,
    );
    await sleep(100);
  }

  async waitForCondition(expr, label, timeoutMs = 15_000) {
    const deadline = Date.now() + timeoutMs;
    while (Date.now() < deadline) {
      try {
        const ok = await this.evalJs(`Boolean((() => { return (${expr}); })())`);
        if (ok) {
          return true;
        }
      } catch {
        // Retry while navigating.
      }
      await sleep(80);
    }
    const diag = await this.evalJs(
      `({ path: location.pathname, testids: [...document.querySelectorAll('[data-testid]')].map(e => e.getAttribute('data-testid')).slice(0, 35) })`,
    ).catch(() => ({}));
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

  async browserContractCall(childId, body, { includeCsrf = true } = {}) {
    return this.evalJs(`(async () => {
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
        '\\\\b\\\\d{6,}:[A-Za-z0-9_-]{20,}\\\\b',
        'i',
      );
      const secPats = [tokPat, /genezis_session/i, /genezis_csrf/i, /postgres(ql)?:\\/\\//i, /-----BEGIN/i];
      const answerPats = [/ch-telegram-channel/i, /ch-other/i, /accepted_rules/i, /other_text/i, /Recommended by a community/i];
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
      return (txt.match(/\\b(?:app|entry|home|settings|reentry|states|roles|unavailable|dialog)\\.[a-zA-Z0-9_.]+\\b/g) || []).slice(0, 10);
    })()`);
    assert(Array.isArray(rawKeys) && rawKeys.length === 0, `${label}: raw i18n keys: ${JSON.stringify(rawKeys)}`);
  }

  async captureScreenshot(filename, minW = 320, minH = 320) {
    await this.evalJs(`new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(() => setTimeout(r, 120))))`);
    const { data } = await this.send('Page.captureScreenshot', { format: 'png', fromSurface: true });
    const buf = Buffer.from(data, 'base64');
    const info = verifyPngBuffer(buf, filename, minW, minH);
    fs.mkdirSync(this.screenshotDir, { recursive: true });
    fs.writeFileSync(path.join(this.screenshotDir, filename), buf);
    console.log(`DEV27_SCREENSHOT ${filename} bytes=${info.bytes} dims=${info.width}x${info.height} sha256=${info.sha256}`);
    return info;
  }

  async getCookies() {
    const res = await this.send('Network.getCookies', { urls: [this.baseUrl] });
    return res.cookies || [];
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
  assert(est.status === 200 && est.json?.result?.reference_id, `direct stepup establish failed: ${est.status}`);
  return est.json.result.reference_id;
}

function buildRulesText(heading, intro, question, rulesBody) {
  return [heading, intro, question, rulesBody].join('\n\n');
}

async function runPhase1(browser, opts) {
  console.log(`DEV27_BROWSER_VERSIONS node=${process.version} chrome=${browser.browserVersion}`);
  const alphaScope = { kind: 'TENANT', tenant_id: 'proj-alpha' };

  // =========================================================================
  // CRITERION 01: Integrated Build, CSP, Vendored TG SDK, DEV-25/26/27 SPA Routes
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

    for (const route of ['/app/owner', '/app/setup', '/app/community', '/app/forms', '/app/onboarding']) {
      const r = await httpJson(`${opts.baseUrl}${route}`, { method: 'GET' });
      assert(r.status === 200 && (r.headers.get('content-type') || '').includes('text/html'), `C01_SPA ${route}`);
    }
    const vendorRes = await httpJson(`${opts.baseUrl}/app/vendor/telegram-web-app.js`, { method: 'GET' });
    assert(vendorRes.status === 200 && (vendorRes.headers.get('cache-control') || '').includes('immutable'), 'C01_VENDOR');

    const smokePage = await browser.newIsolatedPage(opts.baseUrl, opts.screenshotDir, { width: 390, height: 844 });
    try {
      await smokePage.loginPersona('owner', 'home-owner');
      const hasTg = await smokePage.evalJs(`Boolean(window.Telegram && window.Telegram.WebApp)`);
      assert(hasTg, 'C01_BRIDGE vendored Telegram.WebApp missing');
      await smokePage.clickWhenEnabled('[data-testid="nav-setup"]');
      await smokePage.waitForSelector('[data-testid="setup-view"]');
      await smokePage.clickWhenEnabled('[data-testid="nav-community"]');
      await smokePage.waitForSelector('[data-testid="onboarding-workspace-view"]');
      await smokePage.clickWhenEnabled('[data-testid="nav-forms"]');
      await smokePage.waitForSelector('[data-testid="form-config-view"]');
      await smokePage.assertCleanRuntime('C01_SMOKE');
      await smokePage.assertNoSecretOrAnswerLeaks('C01_SMOKE');
    } finally {
      await smokePage.close();
    }
    console.log('DEV27_CRITERION_01=PASS');
  }

  // =========================================================================
  // CRITERION 02, 03, 04 (Scenario A): Community Home/Description, Form Draft, Preview & Publish
  // PNGs: 01_community_home_mobile, 02_community_rules_mobile, 03_form_editor_ru,
  //       04_form_editor_en, 05_form_draft_saved, 06_form_preview,
  //       07_form_publish_confirmation, 08_form_versions
  // =========================================================================
  let gammaFormId = '';
  const RULES_V1_RU = '1. Уважайте участников сообщества и соблюдайте тематику обсуждений.';
  const RULES_V1_EN = '1. Respect community members and keep discussions constructive.';
  const RULES_V2_RU = '1. Обязательное обновление правил v2: соблюдайте кодекс сообщества и верификацию.';
  const RULES_V2_EN = '1. Mandatory rules update v2: follow the updated community charter and verification policy.';

  const ownerPage = await browser.newIsolatedPage(opts.baseUrl, opts.screenshotDir, { width: 390, height: 844 });
  try {
    setStep('C02_COMMUNITY_HOME');
    await ownerPage.loginPersona('owner', 'home-owner');
    await ownerPage.clickWhenEnabled('[data-testid="nav-community"]');
    await ownerPage.waitForSelector('[data-testid="community-home-view"]');
    await ownerPage.waitForGone('[data-testid="community-home-loading"]');

    // Check comm-alpha published home & rules + capture 01 & 02
    await ownerPage.selectOptionWhenPresent('[data-testid="onb-ws-community-select"]', 'comm-alpha');
    await ownerPage.waitForSelector('[data-testid="community-public-card"]');
    await ownerPage.waitForSelector('[data-testid="community-rules-card"]');
    await ownerPage.waitForSelector('[data-testid="community-personal-card"]');
    await ownerPage.assertNoHorizontalOverflow('C02_HOME');
    await ownerPage.captureScreenshot('01_community_home_mobile.png', 320, 320);

    await ownerPage.evalJs(`document.querySelector('[data-testid="community-rules-card"]')?.scrollIntoView({ block: 'start' })`);
    await sleep(120);
    await ownerPage.captureScreenshot('02_community_rules_mobile.png', 320, 320);

    // Switch to comm-gamma (UNCONFIGURED) and update persisted community description via Step-Up
    setStep('C02_DESC_UPDATE');
    await ownerPage.selectOptionWhenPresent('[data-testid="onb-ws-community-select"]', 'comm-gamma');
    await ownerPage.waitForSelector('[data-testid="community-unconfigured-empty"]');
    await ownerPage.clickWhenEnabled('[data-testid="community-edit-description-toggle"]');
    await ownerPage.waitForSelector('[data-testid="community-description-editor-form"]');
    await ownerPage.fillInput(
      '[data-testid="community-description-input"]',
      'Пространство сообщества Gamma для структурированного онбординга участников.',
    );
    const descProofId = await ownerPage.completeStepUp('community-desc-stepup');
    await ownerPage.clickWhenEnabled('[data-testid="community-description-save-btn"]');
    await ownerPage.waitForSelector('[data-testid="community-description-saved-notice"]');
    const descAfter = await ownerPage.textOf('[data-testid="community-description-text"]');
    assert(
      Boolean(descAfter && descAfter.includes('Gamma')),
      `C02_DESC_UPDATE persisted description missing Gamma: ${descAfter}`,
    );

    // B27-01: verify single-use Step-Up proof replay denial on CR-01.settings.update.v1
    const gammaSettingsAfter = await ownerPage.browserContractCall(
      'CR-01.settings.read.v1',
      {
        request_id: randId('req'),
        scope: alphaScope,
        input: { view: 'SETTINGS', community_id: 'comm-gamma' },
      },
      { includeCsrf: false },
    );
    assert(
      gammaSettingsAfter.status === 200 && Number(gammaSettingsAfter.json?.result?.community?.version) >= 2,
      `C02_DESC_REPLAY settings.read failed: status=${gammaSettingsAfter.status} ver=${gammaSettingsAfter.json?.result?.community?.version}`,
    );
    const replayDesc = await ownerPage.browserContractCall('CR-01.settings.update.v1', {
      request_id: randId('req'),
      idempotency_key: randId('idem'),
      expected_version: Number(gammaSettingsAfter.json.result.community.version),
      scope: alphaScope,
      input: {
        intent: 'COMMUNITY_HOME',
        community_id: 'comm-gamma',
        description: 'Повторное использование Step-Up proof должно отклоняться сервером.',
      },
      security_references: { proof_id: descProofId },
    });
    assert(
      replayDesc.status === 409 && replayDesc.json?.code === 'INVALID_STATE',
      `C02_DESC_REPLAY expected 409 INVALID_STATE on consumed proof reuse, got status=${replayDesc.status} code=${replayDesc.json?.code || 'NONE'}`,
    );
    console.log('DEV27_CRITERION_02=PASS');

    // --- C03: Form Draft Configuration (Validation Error -> CREATE v1 -> UPDATE v2) ---
    setStep('C03_FORM_DRAFT');
    await ownerPage.clickWhenEnabled('[data-testid="nav-forms"]');
    await ownerPage.waitForSelector('[data-testid="form-config-view"]');
    await ownerPage.waitForSelector('[data-testid="form-editor-panel"]');
    await ownerPage.selectOptionWhenPresent('[data-testid="form-config-community-select"]', 'comm-gamma');
    await ownerPage.waitForSelector('[data-testid="form-editor-heading-ru"]');

    // Trigger inline HTML validation rejection
    await ownerPage.fillInput('[data-testid="form-editor-heading-ru"]', '<script>bad</script>');
    await ownerPage.clickWhenEnabled('[data-testid="form-editor-save-btn"]');
    await ownerPage.waitForSelector('[data-testid="form-editor-validation-errors"]');

    // Fill clean bilingual RU + EN structured form text & capture 03_form_editor_ru & 04_form_editor_en
    await ownerPage.fillInput('[data-testid="form-editor-heading-ru"]', 'Анкета сообщества Gamma');
    await ownerPage.fillInput(
      '[data-testid="form-editor-intro-ru"]',
      'Расскажите, откуда вы узнали о сообществе, и подтвердите ознакомление с правилами.',
    );
    await ownerPage.fillInput('[data-testid="form-editor-question-ru"]', 'Откуда вы узнали о сообществе Gamma?');
    await ownerPage.fillInput('[data-testid="form-editor-rules-ru"]', RULES_V1_RU);
    await ownerPage.evalJs(`document.querySelector('[data-testid="form-editor-heading-ru"]')?.scrollIntoView({ block: 'start' })`);
    await sleep(100);
    await ownerPage.captureScreenshot('03_form_editor_ru.png', 320, 320);

    await ownerPage.fillInput('[data-testid="form-editor-heading-en"]', 'Gamma Community Onboarding');
    await ownerPage.fillInput(
      '[data-testid="form-editor-intro-en"]',
      'Tell us how you discovered this community and confirm the published rules.',
    );
    await ownerPage.fillInput('[data-testid="form-editor-question-en"]', 'How did you hear about Gamma Community?');
    await ownerPage.fillInput('[data-testid="form-editor-rules-en"]', RULES_V1_EN);
    await ownerPage.evalJs(`document.querySelector('[data-testid="form-editor-heading-en"]')?.scrollIntoView({ block: 'start' })`);
    await sleep(100);
    await ownerPage.captureScreenshot('04_form_editor_en.png', 320, 320);

    // Save draft v1 (CREATE)
    await ownerPage.clickWhenEnabled('[data-testid="form-editor-save-btn"]');
    await ownerPage.waitForSelector('[data-testid="form-editor-save-success"]');
    await ownerPage.waitForSelector('[data-testid="form-editor-form-id-value"]');
    await ownerPage.waitForCondition(
      `(() => { const b = document.querySelector('[data-testid="form-config-draft-badge"]')?.textContent || ''; return b.includes('v1'); })()`,
      'draft created at v1',
    );
    const rawFormId = await ownerPage.textOf('[data-testid="form-editor-form-id-value"]');
    const fallbackFormIdText = await ownerPage.textOf('[data-testid="form-editor-form-id"]');
    const matchedFormId = (rawFormId || fallbackFormIdText || '').match(/form-[A-Za-z0-9-]+/);
    gammaFormId = matchedFormId ? matchedFormId[0] : '';
    assert(/^form-[A-Za-z0-9-]+$/.test(gammaFormId), `C03_FORM_DRAFT invalid form_id after CREATE: ${rawFormId}`);

    // Update draft v2 (UPDATE CAS) & capture 05_form_draft_saved.png
    await ownerPage.fillInput('[data-testid="form-editor-heading-ru"]', 'Анкета сообщества Gamma (ред. 2)');
    await ownerPage.clickWhenEnabled('[data-testid="form-editor-save-btn"]');
    await ownerPage.waitForCondition(
      `(() => { const b = document.querySelector('[data-testid="form-config-draft-badge"]')?.textContent || ''; const s = document.querySelector('[data-testid="form-editor-save-success"]'); return b.includes('v2') && Boolean(s); })()`,
      'draft updated to v2',
    );
    await ownerPage.evalJs(`document.querySelector('[data-testid="form-editor-save-success"]')?.scrollIntoView({ block: 'center' })`);
    await sleep(100);
    await ownerPage.captureScreenshot('05_form_draft_saved.png', 320, 320);
    console.log('DEV27_CRITERION_03=PASS');

    // --- C04: Read-Only Preview + Intent-Bound Step-Up Publish ---
    setStep('C04_PREVIEW_PUBLISH');
    await ownerPage.waitForCondition(
      `(() => { const b = document.querySelector('[data-testid="form-versions-refresh-btn"]'); return Boolean(b && !b.disabled); })()`,
      'versions panel settled before preview',
    );
    await ownerPage.clickWhenEnabled('[data-testid="form-preview-btn"]');
    await ownerPage.waitForSelector('[data-testid="form-preview-dialog"]');
    await ownerPage.waitForSelector('[data-testid="form-preview-readonly-badge"]');
    await ownerPage.captureScreenshot('06_form_preview.png', 320, 320);
    await ownerPage.clickWhenEnabled('[data-testid="form-preview-locale-en"]');
    await sleep(80);
    await ownerPage.clickWhenEnabled('[data-testid="form-preview-dialog"] [data-testid="dialog-close-btn"]');
    await ownerPage.waitForGone('[data-testid="form-preview-dialog"]');

    // Preview MUST NOT publish comm-gamma
    const prePubHome = await ownerPage.browserContractCall(
      'CR-03.home.read.v1',
      { request_id: randId('req'), scope: alphaScope, input: { community_id: 'comm-gamma' } },
      { includeCsrf: false },
    );
    assert(
      prePubHome.status === 200 && prePubHome.json?.result?.publication_state === 'UNCONFIGURED',
      `C04_PREVIEW_READONLY expected UNCONFIGURED before publish, got ${prePubHome.json?.result?.publication_state}`,
    );

    // Publish via intent-bound Step-Up -> PUBLISHED v3
    await ownerPage.waitForCondition(
      `(() => { const b = document.querySelector('[data-testid="form-versions-refresh-btn"]'); return Boolean(b && !b.disabled); })()`,
      'versions panel settled before step-up',
    );
    await ownerPage.completeStepUp('form-publish-stepup');
    await ownerPage.clickWhenEnabled('[data-testid="form-publish-confirm-btn"]');
    await ownerPage.waitForSelector('[data-testid="form-publish-success"]');
    await ownerPage.waitForCondition(
      `(() => { const b = document.querySelector('[data-testid="form-config-published-badge"]')?.textContent || ''; return b.includes('v3'); })()`,
      'comm-gamma published v3',
    );
    await ownerPage.evalJs(`document.querySelector('[data-testid="form-publish-success"]')?.scrollIntoView({ block: 'center' })`);
    await sleep(120);
    const scrollY07 = await ownerPage.evalJs(`Math.round(window.scrollY)`);
    const shot07 = await ownerPage.captureScreenshot('07_form_publish_confirmation.png', 320, 320);

    // V27-01: Frame 08_form_versions.png distinctly on the form version history card & list
    // cleanly below the sticky top header (avoiding bottom-clamp collision with 07).
    await ownerPage.waitForSelector('[data-testid="form-versions-list"]');
    await ownerPage.waitForSelector('[data-testid="form-version-item-v3"]');
    const scrollMetrics08 = await ownerPage.evalJs(`(() => {
      const header = document.querySelector('[data-testid="app-header"]');
      const headerH = header ? Math.ceil(header.getBoundingClientRect().height) : 56;
      const panel = document.querySelector('[data-testid="form-versions-panel"]')
        || document.querySelector('[data-testid="form-versions-list"]');
      const list = document.querySelector('[data-testid="form-versions-list"]');
      const pubSec = document.querySelector('[data-testid="form-publish-section"]');
      if (!panel || !list) return { ok: false };
      const beforeY = Math.round(window.scrollY);
      const panelRect = panel.getBoundingClientRect();
      const targetY = Math.max(0, Math.round(window.scrollY + panelRect.top - headerH - 12));
      window.scrollTo(0, targetY);
      let afterY = Math.round(window.scrollY);
      if (Math.abs(afterY - beforeY) < 24) {
        const listBottomNow = list.getBoundingClientRect().bottom;
        const spaceBelowList = Math.floor(window.innerHeight - listBottomNow);
        const pubH = pubSec ? Math.round(pubSec.getBoundingClientRect().height) : 200;
        const shiftUp = spaceBelowList > 92
          ? Math.max(80, Math.min(220, spaceBelowList - 12))
          : Math.min(220, Math.max(80, pubH - 16));
        window.scrollTo(0, Math.max(0, beforeY - shiftUp));
        afterY = Math.round(window.scrollY);
      }
      const listRect = list.getBoundingClientRect();
      const v3Rect = document.querySelector('[data-testid="form-version-item-v3"]')?.getBoundingClientRect();
      return {
        ok: true,
        beforeY,
        afterY,
        listVisible: listRect.bottom > headerH && listRect.top < window.innerHeight,
        v3Visible: Boolean(v3Rect && v3Rect.bottom > headerH && v3Rect.top < window.innerHeight),
      };
    })()`);
    assert(
      scrollMetrics08.ok && scrollMetrics08.listVisible && scrollMetrics08.v3Visible,
      `V27-01 form-versions-list/v3 not visible in 08_form_versions.png: ${JSON.stringify(scrollMetrics08)}`,
    );
    await sleep(120);
    const shot08 = await ownerPage.captureScreenshot('08_form_versions.png', 320, 320);
    assert(
      shot08.sha256 !== shot07.sha256,
      `V27-01 08_form_versions.png must be visually distinct from 07_form_publish_confirmation.png (both sha256=${shot08.sha256}, scrollY07=${scrollY07}, scrollY08=${scrollMetrics08.afterY})`,
    );

    await ownerPage.assertCleanRuntime('C02_04_OWNER');
    await ownerPage.assertNoSecretOrAnswerLeaks('C02_04_OWNER');
    console.log('DEV27_CRITERION_04=PASS');

    // =========================================================================
    // CRITERION 05 & 06 (Scenario B): Applicant Start, Draft Save, Context Wipe & Resume
    // PNGs: 09_onboarding_start, 10_onboarding_source_choice, 13_onboarding_draft_resumed
    // =========================================================================
    let applicantSubmissionId = '';
    let savedVersionBeforeResume = 0;
    let savedExpiresBeforeResume = '';

    setStep('C05_START');
    const appPage1 = await browser.newIsolatedPage(opts.baseUrl, opts.screenshotDir, { width: 390, height: 844 });
    try {
      await appPage1.loginPersona('applicant', 'home-applicant');
      await appPage1.clickWhenEnabled('[data-testid="nav-community"]');
      await appPage1.waitForSelector('[data-testid="community-home-view"]');
      await appPage1.selectOptionWhenPresent('[data-testid="onb-ws-community-select"]', 'comm-gamma');
      await appPage1.waitForSelector('[data-testid="community-rules-text"]');
      const homeRulesText = await appPage1.textOf('[data-testid="community-rules-text"]');
      assert(Boolean(homeRulesText && homeRulesText.includes('Уважайте')), 'C05_START published rules missing on Community Home');

      await appPage1.clickWhenEnabled('[data-testid="community-start-onboarding-btn"]');
      await appPage1.waitForSelector('[data-testid="onb-landing-view"]');
      await appPage1.waitForSelector('[data-testid="onb-landing-start-btn"]');
      await appPage1.captureScreenshot('09_onboarding_start.png', 320, 320);

      await appPage1.clickWhenEnabled('[data-testid="onb-landing-start-btn"]');
      await appPage1.waitForSelector('[data-testid="onb-form-view"]');
      await appPage1.waitForSelector('[data-testid="onb-form-choice-ch-telegram-channel"]');
      console.log('DEV27_CRITERION_05=PASS');

      // Select KNOWN choice, capture 10_onboarding_source_choice.png, save draft
      setStep('C06_DRAFT_SAVE');
      await appPage1.clickWhenEnabled('[data-testid="onb-form-choice-ch-telegram-channel"]');
      await appPage1.captureScreenshot('10_onboarding_source_choice.png', 320, 320);
      await appPage1.clickWhenEnabled('[data-testid="onb-form-save-btn"]');
      await appPage1.waitForCondition(
        `(() => { const el = document.querySelector('[data-testid="onb-form-save-status"]'); const t = el?.textContent || ''; return /Сохран|Saved/i.test(t) && t.includes('v2'); })()`,
        'onboarding draft saved at v2',
      );

      const selfSnap = await appPage1.browserContractCall(
        'CR-04.onboarding.projection.v1',
        { request_id: randId('req'), scope: alphaScope, input: { community_id: 'comm-gamma', view: 'SELF' } },
        { includeCsrf: false },
      );
      assert(selfSnap.status === 200 && selfSnap.json?.result?.self?.submission_id, 'C06_DRAFT_SAVE missing self projection');
      applicantSubmissionId = selfSnap.json.result.self.submission_id;
      savedVersionBeforeResume = Number(selfSnap.json.result.self.version);
      savedExpiresBeforeResume = String(selfSnap.json.result.self.expires_at);
      assert(selfSnap.json.result.self.grant_state === 'NONE', 'C06_DRAFT_SAVE grant must be NONE');
      assert(selfSnap.json.result.self.form_version === 3, `C06_DRAFT_SAVE expected frozen v3, got ${selfSnap.json.result.self.form_version}`);

      await appPage1.assertCleanRuntime('C05_06_APP1');
      await appPage1.assertNoSecretOrAnswerLeaks('C05_06_APP1');
    } finally {
      await appPage1.close();
    }

    // Fresh isolated browser context: re-auth as applicant -> resume -> verify unchanged version & expires_at
    setStep('C06_RESUME');
    const appPage2 = await browser.newIsolatedPage(opts.baseUrl, opts.screenshotDir, { width: 390, height: 844 });
    let app2Cookies = null;
    try {
      await appPage2.loginPersona('applicant', 'home-applicant');
      await appPage2.clickWhenEnabled('[data-testid="nav-onboarding"]');
      await appPage2.waitForSelector('[data-testid="onb-landing-view"]');
      await appPage2.selectOptionWhenPresent('[data-testid="onb-ws-community-select"]', 'comm-gamma');
      await appPage2.waitForSelector('[data-testid="onb-landing-resume-btn"]');
      await appPage2.clickWhenEnabled('[data-testid="onb-landing-resume-btn"]');
      await appPage2.waitForSelector('[data-testid="onb-form-view"]');
      await appPage2.waitForSelector('[data-testid="onb-form-choice-ch-telegram-channel"]');

      const knownChecked = await appPage2.evalJs(
        `Boolean(document.querySelector('[data-testid="onb-form-choice-ch-telegram-channel"]')?.checked)`,
      );
      assert(knownChecked, 'C06_RESUME saved KNOWN choice was not restored from server');

      const afterResumeSnap = await appPage2.browserContractCall(
        'CR-04.onboarding.projection.v1',
        { request_id: randId('req'), scope: alphaScope, input: { community_id: 'comm-gamma', view: 'SELF' } },
        { includeCsrf: false },
      );
      assert(
        Number(afterResumeSnap.json?.result?.self?.version) === savedVersionBeforeResume,
        `C06_RESUME version mutated on resume: ${afterResumeSnap.json?.result?.self?.version} vs ${savedVersionBeforeResume}`,
      );
      assert(
        String(afterResumeSnap.json?.result?.self?.expires_at) === savedExpiresBeforeResume,
        `C06_RESUME expires_at mutated on resume`,
      );
      await appPage2.captureScreenshot('13_onboarding_draft_resumed.png', 320, 320);
      console.log('DEV27_CRITERION_06=PASS');

      // =========================================================================
      // CRITERION 07 Part 1 (Scenario C): Publish v5 (new choice, SAME rules body)
      //   -> applicant STILL frozen on v3; applicant_2 gets v5!
      // =========================================================================
      setStep('C07_VERSION_ISOLATION');
      const v4Choices = [
        { choice_id: 'ch-telegram-channel', label: 'Канал Telegram', kind: 'KNOWN', label_i18n: { ru: 'Канал Telegram', en: 'Telegram Channel' } },
        { choice_id: 'ch-partner', label: 'Партнёрское приглашение', kind: 'KNOWN', label_i18n: { ru: 'Партнёрское приглашение', en: 'Partner Referral' } },
        { choice_id: 'ch-other', label: 'Другое', kind: 'OTHER', label_i18n: { ru: 'Другое', en: 'Other' } },
        { choice_id: 'ch-unknown', label: 'Не помню / не указывать', kind: 'UNKNOWN', label_i18n: { ru: 'Не помню / не указывать', en: 'Not sure / Prefer not to say' } },
      ];
      const v4Ru = buildRulesText(
        'Анкета сообщества Gamma v5',
        'Укажите источник перехода и ознакомьтесь с правилами.',
        'Откуда вы узнали о сообществе Gamma?',
        RULES_V1_RU,
      );
      const v4En = buildRulesText(
        'Gamma Community Onboarding v5',
        'Tell us how you found Gamma and confirm the rules.',
        'How did you hear about Gamma Community?',
        RULES_V1_EN,
      );
      const d4 = await ownerPage.browserContractCall('CR-04.form.draft.save.v1', {
        request_id: randId('req'),
        idempotency_key: randId('idem'),
        expected_version: 3,
        scope: alphaScope,
        input: {
          community_id: 'comm-gamma',
          write_mode: 'UPDATE',
          choices: v4Choices,
          rules_text: v4Ru,
          rules_i18n: { ru: v4Ru, en: v4En },
        },
      });
      assert(
        d4.status === 200 && d4.json?.result?.version === 4,
        `C07_V4 draft save failed: status=${d4.status} code=${d4.json?.code || 'NONE'} ver=${d4.json?.result?.version}`,
      );

      // Verify CAS conflict on stale expected_version=3
      const staleD4 = await ownerPage.browserContractCall('CR-04.form.draft.save.v1', {
        request_id: randId('req'),
        idempotency_key: randId('idem'),
        expected_version: 3,
        scope: alphaScope,
        input: {
          community_id: 'comm-gamma',
          write_mode: 'UPDATE',
          choices: v4Choices,
          rules_text: v4Ru,
          rules_i18n: { ru: v4Ru, en: v4En },
        },
      });
      assert(
        staleD4.status === 409,
        `C07_CAS stale draft save expected 409, got status=${staleD4.status} code=${staleD4.json?.code || 'NONE'}`,
      );

      const pub5Proof = await mintDirectStepUpProof(ownerPage, alphaScope, 'CR-04.form.publish.v1', gammaFormId);
      const pub5 = await ownerPage.browserContractCall('CR-04.form.publish.v1', {
        request_id: randId('req'),
        idempotency_key: randId('idem'),
        expected_version: 4,
        scope: alphaScope,
        input: {
          community_id: 'comm-gamma',
          form_id: gammaFormId,
          choices: v4Choices,
          rules_text: v4Ru,
          rules_i18n: { ru: v4Ru, en: v4En },
        },
        security_references: { proof_id: pub5Proof },
      });
      assert(
        pub5.status === 200 && pub5.json?.result?.version === 5,
        `C07_PUB5 failed: status=${pub5.status} code=${pub5.json?.code || 'NONE'} ver=${pub5.json?.result?.version}`,
      );

      // Applicant refreshes frozen form -> MUST still be v3 WITHOUT ch-partner!
      await appPage2.clickWhenEnabled('[data-testid="onb-form-refresh-btn"]');
      await appPage2.waitForCondition(
        `(() => { const b = document.querySelector('[data-testid="onb-form-refresh-btn"]'); const v = document.querySelector('[data-testid="onb-form-version-badge"]'); return Boolean(b && !b.disabled && v); })()`,
        'applicant form refresh settled',
      );
      const hasPartnerForApp1 = await appPage2.exists('[data-testid="onb-form-choice-ch-partner"]');
      assert(!hasPartnerForApp1, 'C07_ISOLATION applicant on frozen v3 leaked v5 choice ch-partner');
      const app1FormBadge = await appPage2.textOf('[data-testid="onb-form-version-badge"]');
      assert(Boolean(app1FormBadge && app1FormBadge.includes('v3')), `C07_ISOLATION expected frozen v3 badge, got ${app1FormBadge}`);

      // applicant_2 starts fresh on comm-gamma -> MUST get v5 WITH ch-partner!
      const app2Page = await browser.newIsolatedPage(opts.baseUrl, opts.screenshotDir, { width: 390, height: 844 });
      try {
        await app2Page.loginSyntheticApi('applicant_2');
        const st2 = await app2Page.browserContractCall('CR-04.onboarding.start.v1', {
          request_id: randId('req'),
          idempotency_key: randId('idem'),
          expected_version: 1,
          scope: alphaScope,
          input: { community_id: 'comm-gamma' },
        });
        assert(
          st2.status === 200 && st2.json?.result?.form_version === 5,
          `C07_APP2 expected form_version 5, got status=${st2.status} code=${st2.json?.code || 'NONE'} ver=${st2.json?.result?.form_version}`,
        );
        const f2 = await app2Page.browserContractCall(
          'CR-04.form.read.v1',
          { request_id: randId('req'), scope: alphaScope, input: { submission_id: st2.json.result.submission_id } },
          { includeCsrf: false },
        );
        assert(
          f2.status === 200 && (f2.json?.result?.choices || []).some((c) => c.choice_id === 'ch-partner'),
          `C07_APP2 v5 form missing ch-partner: status=${f2.status} code=${f2.json?.code || 'NONE'}`,
        );

        // =========================================================================
        // CRITERION 08 Part 1 (Scenario D1): Validation Error -> OTHER + Rules -> Submit + Attribution
        // PNGs: 17_onboarding_validation_error, 11_onboarding_other_input,
        //       12_onboarding_rules_acceptance, 14_onboarding_submitted
        // =========================================================================
        setStep('C08_VALIDATION');
        await appPage2.clickWhenEnabled('[data-testid="onb-form-choice-ch-other"]');
        await appPage2.waitForSelector('[data-testid="onb-form-other-input"]');
        await appPage2.clickWhenEnabled('[data-testid="onb-form-submit-btn"]');
        await appPage2.waitForSelector('[data-testid="onb-form-error-summary"]');
        await appPage2.waitForCondition(
          `document.activeElement?.getAttribute('data-testid') === 'onb-form-error-summary'`,
          'C08_VALIDATION focus moved to onb-form-error-summary',
          5_000,
        );
        await appPage2.captureScreenshot('17_onboarding_validation_error.png', 320, 320);

        setStep('C08_SUBMIT');
        await appPage2.fillInput('[data-testid="onb-form-other-input"]', OTHER_ANSWER_TEXT);
        await appPage2.captureScreenshot('11_onboarding_other_input.png', 320, 320);

        await appPage2.clickWhenEnabled('[data-testid="onb-form-rules-checkbox"]');
        await appPage2.evalJs(`document.querySelector('[data-testid="onb-form-rules-checkbox"]')?.scrollIntoView({ block: 'center' })`);
        await sleep(100);
        await appPage2.captureScreenshot('12_onboarding_rules_acceptance.png', 320, 320);

        await appPage2.clickWhenEnabled('[data-testid="onb-form-submit-btn"]');
        await appPage2.waitForSelector('[data-testid="onb-status-view"]');
        await appPage2.waitForSelector('[data-testid="attr-capture-summary"]');
        await appPage2.waitForSelector('[data-testid="attr-observed-badge"]');
        await appPage2.waitForSelector('[data-testid="attr-observed-synthetic-badge"]');
        await appPage2.waitForSelector('[data-testid="attr-self-report-badge"]');

        const obsRouteText = await appPage2.textOf('[data-testid="attr-observed-route"]');
        assert(
          Boolean(obsRouteText && obsRouteText.includes('invite-gamma-synth-01')),
          `C08_SUBMIT observed synthetic invite missing: ${obsRouteText}`,
        );
        const subBadge = await appPage2.textOf('[data-testid="onb-status-submission-badge"]');
        const grantBadge = await appPage2.textOf('[data-testid="onb-status-grant-badge"]');
        assert(Boolean(subBadge && /SUBMITTED|Отправл/i.test(subBadge)), `C08_SUBMIT bad submission badge: ${subBadge}`);
        assert(Boolean(grantBadge && /NONE|Не выдан|Нет/i.test(grantBadge)), `C08_SUBMIT grant badge must be NONE: ${grantBadge}`);
        await appPage2.captureScreenshot('14_onboarding_submitted.png', 320, 320);

        // Verify comm-alpha unobserved route -> observed_invite === null / UNKNOWN
        const alphaStart = await appPage2.browserContractCall('CR-04.onboarding.start.v1', {
          request_id: randId('req'),
          idempotency_key: randId('idem'),
          expected_version: 1,
          scope: alphaScope,
          input: { community_id: 'comm-alpha' },
        });
        assert(alphaStart.status === 200 && alphaStart.json?.result?.submission_id, `C08_ALPHA_START failed: ${alphaStart.status}`);
        const alphaProj = await appPage2.browserContractCall(
          'CR-04.onboarding.projection.v1',
          { request_id: randId('req'), scope: alphaScope, input: { community_id: 'comm-alpha', view: 'SELF' } },
          { includeCsrf: false },
        );
        assert(
          alphaProj.status === 200 && alphaProj.json?.result?.self?.attribution?.observed_invite === null,
          'C08_ALPHA_UNOBSERVED comm-alpha must have observed_invite === null',
        );

        // Save applicant cookies for Phase 2 post-SIGTERM-restart check
        const ck = await appPage2.getCookies();
        const sc = ck.find((c) => c.name === 'genezis_session');
        const cc = ck.find((c) => c.name === 'genezis_csrf');
        assert(sc && cc, 'C08_STATE missing applicant cookies');
        app2Cookies = { sessionCookie: sc.value, csrfCookie: cc.value };

        await appPage2.assertCleanRuntime('C08_APP2');
        await appPage2.assertNoSecretOrAnswerLeaks('C08_APP2');

        // =========================================================================
        // CRITERION 07 Part 2: Publish v7 with MATERIALLY CHANGED rules body
        //   -> applicant_2 IN_PROGRESS becomes EXPIRED / POLICY_REPLACED,
        //      while applicant SUBMITTED stays SUBMITTED!
        // =========================================================================
        setStep('C07_POLICY_REPLACED');
        const v6Ru = buildRulesText(
          'Анкета сообщества Gamma v7',
          'Обновлённые правила сообщества вступают в силу.',
          'Откуда вы узнали о сообществе Gamma?',
          RULES_V2_RU,
        );
        const v6En = buildRulesText(
          'Gamma Community Onboarding v7',
          'Updated community rules now apply.',
          'How did you hear about Gamma Community?',
          RULES_V2_EN,
        );
        const d6 = await ownerPage.browserContractCall('CR-04.form.draft.save.v1', {
          request_id: randId('req'),
          idempotency_key: randId('idem'),
          expected_version: 5,
          scope: alphaScope,
          input: {
            community_id: 'comm-gamma',
            write_mode: 'UPDATE',
            choices: v4Choices,
            rules_text: v6Ru,
            rules_i18n: { ru: v6Ru, en: v6En },
          },
        });
        assert(
          d6.status === 200 && d6.json?.result?.version === 6,
          `C07_V6 draft save failed: status=${d6.status} code=${d6.json?.code || 'NONE'} ver=${d6.json?.result?.version}`,
        );

        // B27-01: verify single-use Step-Up proof replay denial on CR-04.form.publish.v1
        // With active draft v6 present, preconditions pass and proof consumption rejects reuse with 409 INVALID_STATE.
        const replayPub5 = await ownerPage.browserContractCall('CR-04.form.publish.v1', {
          request_id: randId('req'),
          idempotency_key: randId('idem'),
          expected_version: 6,
          scope: alphaScope,
          input: {
            community_id: 'comm-gamma',
            form_id: gammaFormId,
            choices: v4Choices,
            rules_text: v6Ru,
            rules_i18n: { ru: v6Ru, en: v6En },
          },
          security_references: { proof_id: pub5Proof },
        });
        assert(
          replayPub5.status === 409 && replayPub5.json?.code === 'INVALID_STATE',
          `C07_PUB5_REPLAY expected 409 INVALID_STATE on consumed proof reuse, got status=${replayPub5.status} code=${replayPub5.json?.code || 'NONE'}`,
        );

        const pub7Proof = await mintDirectStepUpProof(ownerPage, alphaScope, 'CR-04.form.publish.v1', gammaFormId);
        const pub7 = await ownerPage.browserContractCall('CR-04.form.publish.v1', {
          request_id: randId('req'),
          idempotency_key: randId('idem'),
          expected_version: 6,
          scope: alphaScope,
          input: {
            community_id: 'comm-gamma',
            form_id: gammaFormId,
            choices: v4Choices,
            rules_text: v6Ru,
            rules_i18n: { ru: v6Ru, en: v6En },
          },
          security_references: { proof_id: pub7Proof },
        });
        assert(
          pub7.status === 200 && pub7.json?.result?.version === 7,
          `C07_PUB7 failed: status=${pub7.status} code=${pub7.json?.code || 'NONE'} ver=${pub7.json?.result?.version}`,
        );

        // applicant_2 resumes -> EXPIRED / POLICY_REPLACED!
        await app2Page.navigate('/app/onboarding');
        await app2Page.waitForSelector('[data-testid="onb-landing-view"]');
        await app2Page.selectOptionWhenPresent('[data-testid="onb-ws-community-select"]', 'comm-gamma');
        await app2Page.waitForSelector('[data-testid="onb-landing-expired-banner"]');
        const expReason = await app2Page.textOf('[data-testid="onb-landing-expiry-reason"]');
        assert(
          Boolean(expReason && expReason.includes('POLICY_REPLACED')),
          `C07_POLICY_REPLACED expected POLICY_REPLACED, got ${expReason}`,
        );

        // applicant SUBMITTED stays SUBMITTED!
        const app1StillSub = await appPage2.browserContractCall(
          'CR-04.onboarding.projection.v1',
          { request_id: randId('req'), scope: alphaScope, input: { community_id: 'comm-gamma', view: 'SELF' } },
          { includeCsrf: false },
        );
        assert(
          app1StillSub.status === 200 && app1StillSub.json?.result?.self?.state === 'SUBMITTED',
          `C07_POLICY_REPLACED submitted attempt should remain SUBMITTED, got ${app1StillSub.json?.result?.self?.state}`,
        );
        console.log('DEV27_CRITERION_07=PASS');
      } finally {
        await app2Page.close();
      }
    } finally {
      await appPage2.close();
    }

    assert(app2Cookies && applicantSubmissionId && gammaFormId, 'PHASE1 missing persisted state');
    fs.mkdirSync(path.dirname(opts.stateFile), { recursive: true });
    fs.writeFileSync(
      opts.stateFile,
      JSON.stringify({
        sessionCookie: app2Cookies.sessionCookie,
        csrfCookie: app2Cookies.csrfCookie,
        applicantSubmissionId,
        gammaFormId,
      }),
      { mode: 0o600 },
    );
  } finally {
    await ownerPage.close();
  }
}

async function runPhase2(browser, opts) {
  setStep('C08_RESTART');
  assert(fs.existsSync(opts.stateFile), 'C08_RESTART Phase 2 requires state file from Phase 1');
  const persisted = JSON.parse(fs.readFileSync(opts.stateFile, 'utf8'));
  const alphaScope = { kind: 'TENANT', tenant_id: 'proj-alpha' };

  // =========================================================================
  // CRITERION 08 Part 2: Post-Restart Persistence in Real Chromium UI
  // =========================================================================
  const postPage = await browser.newIsolatedPage(opts.baseUrl, opts.screenshotDir, { width: 390, height: 844 });
  try {
    await postPage.send('Network.setCookie', {
      url: opts.baseUrl,
      name: 'genezis_session',
      value: persisted.sessionCookie,
      path: '/',
      httpOnly: true,
      sameSite: 'Strict',
    });
    await postPage.send('Network.setCookie', {
      url: opts.baseUrl,
      name: 'genezis_csrf',
      value: persisted.csrfCookie,
      path: '/',
      httpOnly: false,
      sameSite: 'Strict',
    });

    await postPage.navigate('/app/onboarding');
    await postPage.waitForSelector('[data-testid="onboarding-workspace-view"]');
    await postPage.selectOptionWhenPresent('[data-testid="onb-ws-community-select"]', 'comm-gamma');
    await postPage.clickWhenEnabled('[data-testid="onb-ws-step-status"]');
    await postPage.waitForSelector('[data-testid="onb-status-view"]');
    await postPage.waitForSelector('[data-testid="attr-capture-summary"]');

    const subBadge = await postPage.textOf('[data-testid="onb-status-submission-badge"]');
    const obsRoute = await postPage.textOf('[data-testid="attr-observed-route"]');
    assert(Boolean(subBadge && /SUBMITTED|Отправл/i.test(subBadge)), `C08_RESTART expected SUBMITTED after Core restart, got ${subBadge}`);
    assert(Boolean(obsRoute && obsRoute.includes('invite-gamma-synth-01')), `C08_RESTART observed_invite lost after Core restart: ${obsRoute}`);
    await postPage.assertNoSecretOrAnswerLeaks('C08_RESTART');
    await postPage.assertCleanRuntime('C08_RESTART');
    console.log('DEV27_CRITERION_08=PASS');

    // --- C10 Part 1: 320x640 narrow mobile + 15_mobile_320px.png ---
    setStep('C10_320PX');
    await postPage.setViewport(320, 640);
    await sleep(120);
    await postPage.assertNoHorizontalOverflow('C10_320PX');
    await postPage.assertTouchTargets('C10_320PX');
    const backH = await postPage.evalJs(`(() => { const b = document.querySelector('[data-testid="nav-back"]'); return b ? Math.round(b.getBoundingClientRect().height) : 0; })()`);
    assert(backH > 0 && backH <= 52, `C10_320PX nav-back wrapped vertically: ${backH}px`);
    await postPage.captureScreenshot('15_mobile_320px.png', 320, 320);

    // --- C10 Part 2: English Locale Switch + Back Nav + 18_onboarding_english.png ---
    setStep('C10_EN_SWITCH');
    await postPage.setViewport(390, 844);
    await postPage.clickWhenEnabled('[data-testid="lang-quick-toggle"]');
    await postPage.waitForCondition(`document.documentElement.lang === 'en'`, 'switched to EN');
    await postPage.assertNoRawI18nKeys('C10_EN');
    const enH1 = await postPage.textOf('h1');
    assert(Boolean(enH1 && !/[А-Яа-яЁё]/.test(enH1)), `C10_EN heading leaked Russian: ${enH1}`);
    await postPage.captureScreenshot('18_onboarding_english.png', 320, 320);

    // Back navigation across onboarding steps
    await postPage.clickWhenEnabled('[data-testid="onb-ws-back-btn"]');
    await postPage.waitForSelector('[data-testid="onb-landing-view"]');

    // Offline banner presentation via CDP offline emulation
    setStep('C10_OFFLINE');
    postPage.allowExpectedNetworkErrors = true;
    await postPage.clickWhenEnabled('[data-testid="onb-ws-step-status"]');
    await postPage.waitForSelector('[data-testid="onb-status-view"]');
    await postPage.send('Network.emulateNetworkConditions', {
      offline: true,
      latency: 0,
      downloadThroughput: 0,
      uploadThroughput: 0,
    });
    await postPage.evalJs(`window.dispatchEvent(new Event('offline'))`);
    await postPage.waitForCondition(`navigator.onLine === false`, 'offline flag');
    await postPage.clickWhenEnabled('[data-testid="onb-status-recheck-btn"]');
    await postPage.waitForSelector('[data-testid="onb-status-offline"]');
    await postPage.send('Network.emulateNetworkConditions', {
      offline: false,
      latency: 0,
      downloadThroughput: -1,
      uploadThroughput: -1,
    });
  } finally {
    await postPage.close();
  }

  // =========================================================================
  // CRITERION 09 (Scenario E): Authority, Privacy & Storage Boundaries
  // =========================================================================
  {
    setStep('C09_ADMIN_DENY');
    const adminPage = await browser.newIsolatedPage(opts.baseUrl, opts.screenshotDir, { width: 390, height: 844 });
    try {
      await adminPage.loginPersona('admin', 'home-admin');
      await adminPage.clickWhenEnabled('[data-testid="nav-forms"]');
      await adminPage.waitForSelector('[data-testid="form-config-view"]');
      await adminPage.selectOptionWhenPresent('[data-testid="form-config-community-select"]', 'comm-gamma');
      await adminPage.waitForSelector('[data-testid="form-publish-forbidden-notice"]');

      const admPubProof = await mintDirectStepUpProof(adminPage, alphaScope, 'CR-04.form.publish.v1', persisted.gammaFormId);
      const admPub = await adminPage.browserContractCall('CR-04.form.publish.v1', {
        request_id: randId('req'),
        idempotency_key: randId('idem'),
        expected_version: 7,
        scope: alphaScope,
        input: {
          community_id: 'comm-gamma',
          form_id: persisted.gammaFormId,
          choices: [
            { choice_id: 'ch-other', label: 'Другое', kind: 'OTHER', label_i18n: { ru: 'Другое', en: 'Other' } },
            { choice_id: 'ch-unknown', label: 'Не помню', kind: 'UNKNOWN', label_i18n: { ru: 'Не помню', en: 'Unknown' } },
          ],
          rules_text: buildRulesText('Заголовок', 'Вступление', 'Вопрос?', 'Правила'),
          rules_i18n: {
            ru: buildRulesText('Заголовок', 'Вступление', 'Вопрос?', 'Правила'),
            en: buildRulesText('Heading', 'Intro', 'Question?', 'Rules'),
          },
        },
        security_references: { proof_id: admPubProof },
      });
      assert(admPub.status === 403, `C09_ADMIN_DENY admin publish expected 403, got ${admPub.status}`);
      await adminPage.assertCleanRuntime('C09_ADMIN');
    } finally {
      await adminPage.close();
    }

    setStep('C09_PRIVACY');
    const app2Iso = await browser.newIsolatedPage(opts.baseUrl, opts.screenshotDir, { width: 390, height: 844 });
    try {
      await app2Iso.loginSyntheticApi('applicant_2');
      const otherRead = await app2Iso.browserContractCall(
        'CR-04.form.read.v1',
        { request_id: randId('req'), scope: alphaScope, input: { submission_id: persisted.applicantSubmissionId } },
        { includeCsrf: false },
      );
      assert(otherRead.status === 403 || otherRead.status === 404, `C09_PRIVACY applicant_2 reading applicant form expected 403/404, got ${otherRead.status}`);
      const otherProj = await app2Iso.browserContractCall(
        'CR-04.onboarding.projection.v1',
        { request_id: randId('req'), scope: alphaScope, input: { community_id: 'comm-gamma', submission_id: persisted.applicantSubmissionId, view: 'SELF' } },
        { includeCsrf: false },
      );
      assert(otherProj.status === 403 || otherProj.status === 404, `C09_PRIVACY applicant_2 reading applicant proj expected 403/404, got ${otherProj.status}`);
    } finally {
      await app2Iso.close();
    }

    setStep('C09_FOREIGN');
    const foreignPage = await browser.newIsolatedPage(opts.baseUrl, opts.screenshotDir, { width: 390, height: 844 });
    try {
      await foreignPage.loginPersona('foreign_owner', 'home-owner');
      const fHome = await foreignPage.browserContractCall(
        'CR-03.home.read.v1',
        { request_id: randId('req'), scope: alphaScope, input: { community_id: 'comm-gamma' } },
        { includeCsrf: false },
      );
      assert(fHome.status === 403 || fHome.status === 404, `C09_FOREIGN foreign_owner on comm-gamma expected 403/404, got ${fHome.status}`);
      const fProj = await foreignPage.browserContractCall(
        'CR-04.onboarding.projection.v1',
        { request_id: randId('req'), scope: alphaScope, input: { community_id: 'comm-gamma', view: 'EDITOR' } },
        { includeCsrf: false },
      );
      assert(fProj.status === 403 || fProj.status === 404, `C09_FOREIGN foreign_owner editor proj expected 403/404, got ${fProj.status}`);
    } finally {
      await foreignPage.close();
    }
    console.log('DEV27_CRITERION_09=PASS');
  }

  // =========================================================================
  // CRITERION 10 Part 3: 1280x800 Desktop Responsive, Tab A11y, Reduced Motion, 18 PNG Check
  // PNG: 16_desktop_responsive.png
  // =========================================================================
  {
    setStep('C10_DESKTOP');
    const deskPage = await browser.newIsolatedPage(opts.baseUrl, opts.screenshotDir, { width: 1280, height: 800 });
    try {
      await deskPage.loginPersona('owner', 'home-owner');
      await deskPage.clickWhenEnabled('[data-testid="nav-forms"]');
      await deskPage.waitForSelector('[data-testid="form-config-view"]');
      await deskPage.selectOptionWhenPresent('[data-testid="form-config-community-select"]', 'comm-gamma');
      await deskPage.waitForSelector('[data-testid="form-versions-list"]');
      await deskPage.assertNoHorizontalOverflow('C10_1280PX');

      // Keyboard Tab traversal (>= 3 distinct interactive elements)
      await deskPage.evalJs(`document.querySelector('[data-testid="lang-quick-toggle"]').focus()`);
      const seen = new Set();
      for (let i = 0; i < 4; i += 1) {
        await deskPage.send('Input.dispatchKeyEvent', { type: 'keyDown', key: 'Tab', code: 'Tab', windowsVirtualKeyCode: 9, nativeVirtualKeyCode: 9 });
        await deskPage.send('Input.dispatchKeyEvent', { type: 'keyUp', key: 'Tab', code: 'Tab', windowsVirtualKeyCode: 9, nativeVirtualKeyCode: 9 });
        await sleep(40);
        const info = await deskPage.evalJs(`(() => {
          const el = document.activeElement;
          return el ? el.tagName + '|' + (el.getAttribute('data-testid') || el.id || '') : 'NONE';
        })()`);
        assert(!info.startsWith('BODY|') && !info.startsWith('HTML|') && info !== 'NONE', `C10_TAB lost focus: ${info}`);
        seen.add(info);
      }
      assert(seen.size >= 3, `C10_TAB expected >= 3 distinct elements, got ${seen.size}`);

      // OS prefers-reduced-motion emulation
      await deskPage.send('Emulation.setEmulatedMedia', { features: [{ name: 'prefers-reduced-motion', value: 'reduce' }] });
      await deskPage.waitForCondition(`document.documentElement.dataset.reducedMotion === 'true'`, 'C10_MOTION reduce');
      await deskPage.send('Emulation.setEmulatedMedia', { features: [{ name: 'prefers-reduced-motion', value: 'no-preference' }] });
      await deskPage.waitForCondition(`document.documentElement.dataset.reducedMotion === 'false'`, 'C10_MOTION reset');

      await deskPage.captureScreenshot('16_desktop_responsive.png', 1200, 600);
      await deskPage.assertCleanRuntime('C10_DESKTOP');
      await deskPage.assertNoSecretOrAnswerLeaks('C10_DESKTOP');
    } finally {
      await deskPage.close();
    }

    // Verify all 18 required PNGs on disk
    setStep('C10_PNGS');
    for (const spec of REQUIRED_SCREENSHOTS) {
      const fullPath = path.join(opts.screenshotDir, spec.name);
      assert(fs.existsSync(fullPath), `C10_PNGS missing screenshot: ${spec.name}`);
      verifyPngBuffer(fs.readFileSync(fullPath), spec.name, spec.minW, spec.minH);
    }
    console.log('DEV27_CRITERION_10=PASS');
    console.log('TELEGRAM_LIVE_GUI_NOT_RUN=true');
  }
}

async function main() {
  const opts = parseArgs(process.argv.slice(2));
  const chromeBin = resolveChromeBin(opts.chromeBin);
  const browser = await CdpBrowser.launch(chromeBin);
  try {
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
  const tokRegex = new RegExp(
    `(?:${['DEV14', 'TEST'].join('_')}|${['DEV26', 'TEST'].join('_')}|${['DEV27', 'TEST'].join('_')}):\\S+`,
    'gi',
  );
  const rawMsg = String(err && err.message ? err.message : err)
    .replace(tokRegex, '[REDACTED_TOKEN]')
    .replace(/\b\d{6,}:[A-Za-z0-9_-]{20,}\b/g, '[REDACTED_TG_TOKEN]')
    .replace(/postgres(?:ql)?:\/\/\S+/gi, '[REDACTED_DSN]')
    .replace(/genezis_session=[^;\s]+/gi, 'genezis_session=[REDACTED]')
    .replace(/genezis_csrf=[^;\s]+/gi, 'genezis_csrf=[REDACTED]')
    .replace(/\b[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}\b/g, '[REDACTED_EMAIL]');
  const hasTag = /^(?:ASSERTION_FAILED:\s*)?C\d{2}(?:_[A-Z0-9_]+)?\b/.test(rawMsg);
  const safeMsg = hasTag ? rawMsg : `${currentStepTag} ${rawMsg}`;
  console.error(`DEV27_BROWSER_FAIL: ${safeMsg}`);
  process.exit(1);
});
