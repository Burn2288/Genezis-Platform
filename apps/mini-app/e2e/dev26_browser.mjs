#!/usr/bin/env node
/**
 * DEV-26 Stream 9: Pure Node.js 22.14.0 ESM Headless Chromium CDP E2E Harness.
 *
 * ZERO external npm dependencies (uses only node:* built-ins + global WebSocket/fetch).
 * Drives real headless Chromium against live `genezis-core serve --mode all` over
 * loopback HTTP across two phases split by a real `genezis-core` SIGTERM restart:
 *   - Phase 1: C01, C02, C03, C04, C05, C07, C06, C08 (Rotate/Transfer/Disconnect), C09 + PNGs 01..13
 *   - Phase 2 (after real Core SIGTERM restart): C08 durability verification, C10 + PNGs 14..16
 *
 * Security / stdout hygiene:
 * - NEVER prints raw tokens (DEV14_TEST:/DEV26_TEST:/digits:secret), cookies, CSRF tokens,
 *   adapter secrets, DSNs, or private keys.
 * - Safe ASCII markers only:
 *     DEV26_BROWSER_VERSIONS node=... chrome=...
 *     DEV26_SCREENSHOT <name> bytes=<N> dims=<W>x<H> sha256=<HEX>
 *     DEV26_CRITERION_01=PASS .. DEV26_CRITERION_10=PASS
 */

import { spawn, spawnSync } from 'node:child_process';
import crypto from 'node:crypto';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';

const REQUIRED_SCREENSHOTS = [
  { name: '01_projects_mobile.png', minW: 320, minH: 320 },
  { name: '02_project_setup_mobile.png', minW: 320, minH: 320 },
  { name: '03_team_list_mobile.png', minW: 320, minH: 320 },
  { name: '04_team_invitation_mobile.png', minW: 320, minH: 320 },
  { name: '05_team_grants_mobile.png', minW: 320, minH: 320 },
  { name: '06_custody_safe_status.png', minW: 320, minH: 320 },
  { name: '07_binding_staged.png', minW: 320, minH: 320 },
  { name: '08_binding_active.png', minW: 320, minH: 320 },
  { name: '09_resources_rights.png', minW: 320, minH: 320 },
  { name: '10_rotation_confirmation.png', minW: 320, minH: 320 },
  { name: '11_transfer_confirmation.png', minW: 320, minH: 320 },
  { name: '12_binding_disconnected.png', minW: 320, minH: 320 },
  { name: '13_diagnostics_scoped.png', minW: 320, minH: 320 },
  { name: '14_mobile_320px.png', minW: 320, minH: 320 },
  { name: '15_desktop_responsive.png', minW: 1200, minH: 600 },
  { name: '16_english_management.png', minW: 320, minH: 320 },
];

const PNG_MAGIC = Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]);
let currentStepTag = 'C01_INIT';

function setStep(tag) {
  currentStepTag = tag;
}

function synthToken(suffix) {
  return `${['DEV26', 'TEST'].join('_')}:${suffix}`;
}

function fakeTelegramToken() {
  return `${'123456789'}:${'A'.repeat(28)}`;
}

function parseArgs(argv) {
  const opts = {
    phase: null,
    baseUrl: null,
    adapterSecretFile: null,
    screenshotDir: null,
    stateFile: null,
    chromeBin: process.env.DEV26_CHROME_BIN || process.env.DEV25_CHROME_BIN || null,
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
    const userDataDir = fs.mkdtempSync(path.join(os.tmpdir(), 'dev26-chrome-profile-'));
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
      `({ path: location.pathname, testids: [...document.querySelectorAll('[data-testid]')].map(e => e.getAttribute('data-testid')).slice(0, 30) })`,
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

  async valueOf(selector) {
    return this.evalJs(
      `(() => { const el = document.querySelector(${JSON.stringify(selector)}); return el ? (el.value ?? '') : null; })()`,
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

  async selectFirstNonEmptyOption(selector, preferPredicate = null) {
    await this.waitForSelector(selector);
    const chosen = await this.evalJs(`(() => {
      const el = document.querySelector(${JSON.stringify(selector)});
      if (!el) return null;
      const opts = [...el.options].filter((o) => o.value && !o.disabled);
      if (opts.length === 0) return null;
      let target = opts[0];
      const pred = ${preferPredicate ? `(${preferPredicate})` : 'null'};
      if (pred) {
        const found = opts.find((o) => pred(o.value, o.textContent || ''));
        if (found) target = found;
      }
      const setter = Object.getOwnPropertyDescriptor(window.HTMLSelectElement.prototype, 'value').set;
      setter.call(el, target.value);
      el.dispatchEvent(new Event('input', { bubbles: true }));
      el.dispatchEvent(new Event('change', { bubbles: true }));
      return target.value;
    })()`);
    assert(Boolean(chosen), `selectFirstNonEmptyOption(${selector}) had no matching option`);
    return chosen;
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

  async assertNoSecretLeaks(label) {
    const leaks = await this.evalJs(`(() => {
      const bad = [];
      const tokPat = new RegExp(['DEV14', 'TEST:'].join('_') + '|' + ['DEV26', 'TEST:'].join('_') + '|\\\\b\\\\d{6,}:[A-Za-z0-9_-]{20,}\\\\b', 'i');
      const secPats = [tokPat, /genezis_session/i, /genezis_csrf/i, /postgres(ql)?:\\/\\//i, /-----BEGIN/i];
      for (const [name, store] of [['localStorage', window.localStorage], ['sessionStorage', window.sessionStorage]]) {
        for (let i = 0; i < store.length; i += 1) {
          const k = store.key(i) || '';
          const v = store.getItem(k) || '';
          if (secPats.some((p) => p.test(k) || p.test(v))) {
            bad.push(name + ':' + k);
          }
        }
      }
      const bodyText = document.body.innerText || '';
      if (tokPat.test(bodyText) || /genezis_session=/i.test(bodyText) || /postgres(ql)?:\\/\\//i.test(bodyText)) {
        bad.push('DOM_TEXT_SECRET');
      }
      return bad;
    })()`);
    assert(Array.isArray(leaks) && leaks.length === 0, `${label}: secret leak detected: ${JSON.stringify(leaks)}`);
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
      const els = document.querySelectorAll('button, a[href], select, input[type="checkbox"], [role="button"], [role="switch"]');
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
    console.log(`DEV26_SCREENSHOT ${filename} bytes=${info.bytes} dims=${info.width}x${info.height} sha256=${info.sha256}`);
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

async function runPhase1(browser, opts) {
  console.log(`DEV26_BROWSER_VERSIONS node=${process.version} chrome=${browser.browserVersion}`);

  // =========================================================================
  // CRITERION 01: Signed Web Bundle, Strict CSP, Caching, DEV-26 SPA Routes
  // =========================================================================
  {
    setStep('C01_CSP');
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
      assert(csp.includes(d), `C01_CSP missing directive ${d}`);
    }
    assert(!csp.includes('unsafe-eval'), 'C01_CSP unsafe-eval forbidden');

    setStep('C01_ASSETS');
    for (const spaRoute of ['/app/bootstrap', '/app/setup', '/app/team', '/app/diagnostics']) {
      const r = await httpJson(`${opts.baseUrl}${spaRoute}`, { method: 'GET' });
      assert(r.status === 200 && (r.headers.get('content-type') || '').includes('text/html'), `C01_SPA ${spaRoute}`);
    }
    const vendorRes = await httpJson(`${opts.baseUrl}/app/vendor/telegram-web-app.js`, { method: 'GET' });
    assert(vendorRes.status === 200 && (vendorRes.headers.get('cache-control') || '').includes('immutable'), 'C01_VENDOR');
    const travRes = await httpJson(`${opts.baseUrl}/app/..%2Frelease.json`, { method: 'GET' });
    assert(travRes.status === 400, `C01_TRAVERSAL expected 400, got ${travRes.status}`);

    const page = await browser.newIsolatedPage(opts.baseUrl, opts.screenshotDir);
    try {
      await page.navigate('/app/entry');
      await page.waitForSelector('[data-testid="entry-bootstrap-btn"]');
      const hasTg = await page.evalJs(`Boolean(window.Telegram && window.Telegram.WebApp)`);
      assert(hasTg, 'C01_BRIDGE vendored Telegram.WebApp missing');
      await page.assertCleanRuntime('C01_RUNTIME');
      await page.assertNoSecretLeaks('C01_SECRETS');
    } finally {
      await page.close();
    }
    console.log('DEV26_CRITERION_01=PASS');
  }

  // =========================================================================
  // CRITERION 02: Bootstrap Identity, Bot Token Rejection, Project Create & FIRST_OWNER Activation
  //               PNGs: 01_projects_mobile.png, 02_project_setup_mobile.png
  // =========================================================================
  let bootProjectId = '';
  {
    setStep('C02_BOOTSTRAP');
    const bootPage = await browser.newIsolatedPage(opts.baseUrl, opts.screenshotDir, { width: 390, height: 844 });
    try {
      await bootPage.navigate('/app/entry');
      await bootPage.clickWhenEnabled('[data-testid="entry-bootstrap-btn"]');
      await bootPage.waitForSelector('[data-testid="bootstrap-view"]');

      // Negative probe: raw bot token cannot serve as owner identity proof (403)
      setStep('C02_TOKEN_REJECT');
      await bootPage.clickWhenEnabled('[data-testid="bootstrap-token-reject-btn"]');
      await bootPage.waitForSelector('[data-testid="bootstrap-token-reject-error"]');
      await bootPage.waitForSelector('[data-testid="bootstrap-token-rejected-badge"]');
      await bootPage.assertNoSecretLeaks('C02_TOKEN_REJECT');

      // Establish BOOTSTRAP_RESTRICTED session
      setStep('C02_ESTABLISH');
      await bootPage.clickWhenEnabled('[data-testid="bootstrap-establish-btn"]');
      await bootPage.waitForSelector('[data-testid="bootstrap-session-details"]');

      // BOOTSTRAP_RESTRICTED session MUST be rejected 403 on ordinary tenant team contract
      const restrictedDeny = await bootPage.browserContractCall(
        'CR-12.team.list.v1',
        { request_id: randId('req'), scope: { kind: 'TENANT', tenant_id: 'proj-alpha' }, input: {} },
        { includeCsrf: false },
      );
      assert(
        restrictedDeny.status === 403,
        `C02_RESTRICTED expected 403 on tenant team.list, got ${restrictedDeny.status}`,
      );

      // Create STAGED project
      setStep('C02_CREATE_PROJECT');
      await bootPage.fillInput('[data-testid="bootstrap-project-name-input"]', 'Bootstrap Launch Community');
      await bootPage.clickWhenEnabled('[data-testid="bootstrap-create-project-btn"]');
      await bootPage.waitForSelector('[data-testid="bootstrap-staged-project"]');
      bootProjectId = await bootPage.textOf('[data-testid="bootstrap-staged-project-id"]');
      assert(Boolean(bootProjectId), 'C02_CREATE_PROJECT missing staged project id');

      // Step-Up & FIRST_OWNER activation (STAGED -> ACTIVE + session upgrade)
      setStep('C02_ACTIVATE_OWNER');
      await bootPage.completeStepUp('bootstrap-stepup');
      await bootPage.clickWhenEnabled('[data-testid="bootstrap-activate-owner-btn"]');
      await bootPage.waitForSelector('[data-testid="bootstrap-activated-card"]');

      // Open Setup -> Projects tab and capture 01_projects_mobile.png & 02_project_setup_mobile.png
      setStep('C02_SETUP_VERIFY');
      await bootPage.clickWhenEnabled('[data-testid="bootstrap-open-setup-btn"]');
      await bootPage.waitForSelector('[data-testid="setup-view"]');
      await bootPage.waitForSelector('[data-testid="projects-setup-panel"]');
      await bootPage.waitForSelector(`[data-testid="project-item-${bootProjectId}"]`);
      await bootPage.assertNoHorizontalOverflow('C02_PROJECTS');
      await bootPage.captureScreenshot('01_projects_mobile.png', 320, 320);

      // Switch to Resources tab in SetupView to capture 02_project_setup_mobile.png
      await bootPage.clickWhenEnabled('[data-testid="setup-tab-resources"]');
      await bootPage.waitForSelector('[data-testid="resources-panel"]');
      await bootPage.assertNoHorizontalOverflow('C02_SETUP');
      await bootPage.captureScreenshot('02_project_setup_mobile.png', 320, 320);
      await bootPage.assertCleanRuntime('C02_BOOT');
      await bootPage.assertNoSecretLeaks('C02_BOOT');
    } finally {
      await bootPage.close();
    }

    // Verify persistence across relogin as bootstrap_owner
    setStep('C02_RELOGIN');
    const reloginPage = await browser.newIsolatedPage(opts.baseUrl, opts.screenshotDir, { width: 390, height: 844 });
    try {
      await reloginPage.loginPersona('bootstrap_owner', 'home-owner');
      await reloginPage.clickWhenEnabled('[data-testid="nav-setup"]');
      await reloginPage.waitForSelector(`[data-testid="project-item-${bootProjectId}"]`);
      await reloginPage.assertCleanRuntime('C02_RELOGIN');
    } finally {
      await reloginPage.close();
    }
    console.log('DEV26_CRITERION_02=PASS');
  }

  // =========================================================================
  // CRITERION 03 & 04: Team Invitations, Subset Delegation Denial, Separate Context Accept,
  //                    Live Revoke & Cross-Tenant Isolation
  //                    PNGs: 03_team_list_mobile.png, 04_team_invitation_mobile.png, 05_team_grants_mobile.png
  // =========================================================================
  {
    setStep('C03_TEAM_LIST');
    const ownerPage = await browser.newIsolatedPage(opts.baseUrl, opts.screenshotDir, { width: 390, height: 844 });
    const inviteePage = await browser.newIsolatedPage(opts.baseUrl, opts.screenshotDir, { width: 390, height: 844 });
    try {
      await ownerPage.loginPersona('owner', 'home-owner');
      await ownerPage.clickWhenEnabled('[data-testid="nav-team"]');
      await ownerPage.waitForSelector('[data-testid="team-view"]');
      await ownerPage.waitForSelector('[data-testid="team-members-list"]');
      await ownerPage.assertNoHorizontalOverflow('C03_TEAM_LIST');
      await ownerPage.captureScreenshot('03_team_list_mobile.png', 320, 320);

      // Verify delegation subset denial: owner lacks diagnostics.read -> 403 FORBIDDEN
      setStep('C03_SUBSET_DENY');
      const subsetProof = await mintDirectStepUpProof(
        ownerPage,
        { kind: 'TENANT', tenant_id: 'proj-alpha' },
        'CR-12.capability.invite.v1',
      );
      const subsetDeny = await ownerPage.browserContractCall('CR-12.capability.invite.v1', {
        request_id: randId('req'),
        idempotency_key: randId('idem'),
        expected_version: 1,
        scope: { kind: 'TENANT', tenant_id: 'proj-alpha' },
        input: {
          recipient_selector: 'subj-dev26-invitee',
          role_label: 'ADMIN',
          capabilities: ['diagnostics.read'],
        },
        security_references: { proof_id: subsetProof },
      });
      assert(
        subsetDeny.status === 403,
        `C03_SUBSET_DENY owner delegating unheld diagnostics.read expected 403, got ${subsetDeny.status}`,
      );

      // Cross-tenant isolation: owner cannot list foreign proj-beta team
      const crossTeam = await ownerPage.browserContractCall(
        'CR-12.team.list.v1',
        { request_id: randId('req'), scope: { kind: 'TENANT', tenant_id: 'proj-beta' }, input: {} },
        { includeCsrf: false },
      );
      assert(
        crossTeam.status === 403 || crossTeam.status === 404,
        `C04_CROSS_TENANT proj-beta team.list expected 403/404, got ${crossTeam.status}`,
      );

      // Invite invitee via UI with team.read + binding.read
      setStep('C03_INVITE_UI');
      await ownerPage.fillInput('[data-testid="team-invite-recipient"]', 'subj-dev26-invitee');
      for (const cap of ['team.read', 'binding.read']) {
        const capSel = `[data-testid="team-invite-cap-${cap}"]`;
        const checked = await ownerPage.evalJs(`Boolean(document.querySelector(${JSON.stringify(capSel)})?.checked)`);
        if (!checked) {
          await ownerPage.clickWhenEnabled(capSel);
        }
      }
      await ownerPage.selectOptionWhenPresent('[data-testid="team-stepup-action-select"]', 'CR-12.capability.invite.v1');
      await ownerPage.completeStepUp('team-stepup');
      await ownerPage.clickWhenEnabled('[data-testid="team-invite-submit-btn"]');
      await ownerPage.waitForSelector('[data-testid="team-mutation-success"]');
      await ownerPage.waitForSelector('[data-testid="team-invitations-list"] [data-testid^="team-invitation-card-"]');

      const invId = await ownerPage.evalJs(`(() => {
        const card = document.querySelector('[data-testid^="team-invitation-card-"]');
        return card ? (card.getAttribute('data-testid') || '').replace('team-invitation-card-', '') : '';
      })()`);
      assert(Boolean(invId), 'C03_INVITE_UI missing created invitation ID');
      await ownerPage.captureScreenshot('04_team_invitation_mobile.png', 320, 320);

      // Separate isolated browser context: invitee verifies PENDING grants ZERO capability -> accepts -> verifies 200
      setStep('C04_INVITEE_ACCEPT');
      await inviteePage.loginPersona('invitee', 'home-member');
      const beforeAccept = await inviteePage.browserContractCall(
        'CR-12.team.list.v1',
        { request_id: randId('req'), scope: { kind: 'TENANT', tenant_id: 'proj-alpha' }, input: {} },
        { includeCsrf: false },
      );
      assert(
        beforeAccept.status === 403,
        `C04_PENDING_ZERO_CAP expected 403 before accept, got ${beforeAccept.status}`,
      );

      await inviteePage.clickWhenEnabled('[data-testid="nav-team"]');
      await inviteePage.waitForSelector('[data-testid="team-direct-accept-panel"]');
      await inviteePage.fillInput('[data-testid="team-direct-accept-id"]', invId);
      await inviteePage.fillInput('[data-testid="team-direct-accept-version"]', '1');
      await inviteePage.clickWhenEnabled('[data-testid="team-direct-accept-btn"]');
      await inviteePage.waitForSelector('[data-testid="team-mutation-success"]');

      const afterAccept = await inviteePage.browserContractCall(
        'CR-12.team.list.v1',
        { request_id: randId('req'), scope: { kind: 'TENANT', tenant_id: 'proj-alpha' }, input: {} },
        { includeCsrf: false },
      );
      assert(afterAccept.status === 200, `C04_AFTER_ACCEPT expected 200, got ${afterAccept.status}`);

      // Back on Owner page: refresh -> verify active member card -> capture 05_team_grants_mobile.png -> revoke grant
      setStep('C04_OWNER_REVOKE');
      await ownerPage.clickWhenEnabled('[data-testid="team-refresh-btn"]');
      await ownerPage.waitForSelector('[data-testid="team-member-card-subj-dev26-invitee"]');
      await ownerPage.captureScreenshot('05_team_grants_mobile.png', 320, 320);

      const inviteeGrantId = await ownerPage.evalJs(`(() => {
        const btn = document.querySelector('[data-testid="team-member-card-subj-dev26-invitee"] [data-testid^="team-revoke-btn-"]');
        return btn ? (btn.getAttribute('data-testid') || '').replace('team-revoke-btn-', '') : '';
      })()`);
      assert(Boolean(inviteeGrantId), 'C04_OWNER_REVOKE missing invitee grant ID on revoke button');
      await ownerPage.selectOptionWhenPresent('[data-testid="team-stepup-action-select"]', 'CR-12.capability.revoke.v1');
      await ownerPage.selectOptionWhenPresent('[data-testid="team-stepup-target-select"]', inviteeGrantId);
      await ownerPage.completeStepUp('team-stepup');
      await ownerPage.clickWhenEnabled(`[data-testid="team-revoke-btn-${inviteeGrantId}"]`);
      await ownerPage.waitForSelector('[data-testid="team-mutation-success"]');

      // Invitee's protected call IMMEDIATELY fails 403 after revocation
      const afterRevoke = await inviteePage.browserContractCall(
        'CR-12.team.list.v1',
        { request_id: randId('req'), scope: { kind: 'TENANT', tenant_id: 'proj-alpha' }, input: {} },
        { includeCsrf: false },
      );
      assert(afterRevoke.status === 403, `C04_AFTER_REVOKE expected 403, got ${afterRevoke.status}`);

      await ownerPage.assertCleanRuntime('C03_04_OWNER');
      await inviteePage.assertCleanRuntime('C03_04_INVITEE');
      await ownerPage.assertNoSecretLeaks('C03_04_OWNER');
    } finally {
      await ownerPage.close();
      await inviteePage.close();
    }
    console.log('DEV26_CRITERION_03=PASS');
    console.log('DEV26_CRITERION_04=PASS');
  }

  // =========================================================================
  // CRITERION 05 (Custody), 07 (Resources), 06 (Staging/Activation/Uniqueness),
  //           08 Part 1 (Rotate, Dual-Approval Transfer, Disconnect)
  // PNGs: 06_custody_safe_status, 09_resources_rights, 07_binding_staged,
  //       08_binding_active, 10_rotation_confirmation, 11_transfer_confirmation,
  //       12_binding_disconnected
  // =========================================================================
  let persistedOwnerState = null;
  {
    const setupPage = await browser.newIsolatedPage(opts.baseUrl, opts.screenshotDir, { width: 390, height: 844 });
    try {
      await setupPage.loginPersona('owner', 'home-owner');
      await setupPage.clickWhenEnabled('[data-testid="nav-setup"]');
      await setupPage.waitForSelector('[data-testid="setup-view"]');

      // --- C05: Custody Intake (Reject real Telegram token format, accept synthetic primary, clear input, zero leaks) ---
      setStep('C05_CUSTODY');
      await setupPage.clickWhenEnabled('[data-testid="setup-tab-custody"]');
      await setupPage.waitForSelector('[data-testid="custody-panel"]');

      // Real Telegram token format rejected 400 and input cleared
      await setupPage.completeStepUp('custody-stepup');
      await setupPage.fillInput('[data-testid="custody-token-input"]', fakeTelegramToken());
      await setupPage.clickWhenEnabled('[data-testid="custody-submit-btn"]');
      await setupPage.waitForSelector('[data-testid="custody-submit-error"]');
      const afterBadInput = await setupPage.valueOf('[data-testid="custody-token-input"]');
      assert(afterBadInput === '', 'C05_CUSTODY token input must clear even on rejected intake');

      // Synthetic primary token accepted, cleared immediately, safe status persisted
      await setupPage.completeStepUp('custody-stepup');
      await setupPage.selectOption('[data-testid="custody-purpose-select"]', 'STAGE');
      await setupPage.fillInput('[data-testid="custody-token-input"]', synthToken('bot-900001-primary'));
      await setupPage.clickWhenEnabled('[data-testid="custody-submit-btn"]');
      await setupPage.waitForSelector('[data-testid="custody-intake-success"]');
      await setupPage.waitForSelector('[data-testid="custody-status-list"] [data-testid^="custody-receipt-item-"]');
      const afterGoodInput = await setupPage.valueOf('[data-testid="custody-token-input"]');
      assert(afterGoodInput === '', 'C05_CUSTODY token input must clear immediately after intake');
      await setupPage.assertNoSecretLeaks('C05_CUSTODY');
      await setupPage.captureScreenshot('06_custody_safe_status.png', 320, 320);
      console.log('DEV26_CRITERION_05=PASS');

      // --- C07: Resources Register & Verify (Insufficient -> REJECTED, Unknown -> UNKNOWN, Sufficient -> VERIFIED + CAS Rename) ---
      setStep('C07_RESOURCES');
      await setupPage.clickWhenEnabled('[data-testid="setup-tab-resources"]');
      await setupPage.waitForSelector('[data-testid="resources-panel"]');
      await setupPage.waitForGone('[data-testid="resources-loading"]');
      await setupPage.waitForCondition(
        `(() => { const b = document.querySelector('[data-testid="resources-refresh-btn"]'); return Boolean(b && !b.disabled); })()`,
        'resources initial load settled',
      );

      const registerAndGetId = async (name, chatId) => {
        const beforeIds = await setupPage.evalJs(
          `[...document.querySelectorAll('[data-testid^="resource-item-"]')].map(e => e.getAttribute('data-testid'))`,
        );
        await setupPage.selectOptionWhenPresent('[data-testid="resource-stepup-action-select"]', 'CR-01.resource.register.v1');
        await setupPage.completeStepUp('resource-stepup');
        await setupPage.fillInput('[data-testid="resource-name-input"]', name);
        await setupPage.fillInput('[data-testid="resource-chat-input"]', chatId);
        await setupPage.clickWhenEnabled('[data-testid="resource-register-btn"]');
        await setupPage.waitForCondition(
          `document.querySelectorAll('[data-testid^="resource-item-"]').length > ${beforeIds.length}`,
          `resource registered (${name})`,
        );
        await setupPage.waitForCondition(
          `(() => { const b = document.querySelector('[data-testid="resources-refresh-btn"]'); return Boolean(b && !b.disabled); })()`,
          `resources settled after register (${name})`,
        );
        const afterIds = await setupPage.evalJs(
          `[...document.querySelectorAll('[data-testid^="resource-item-"]')].map(e => e.getAttribute('data-testid'))`,
        );
        const added = afterIds.find((id) => !beforeIds.includes(id));
        assert(Boolean(added), `C07_RESOURCES missing newly registered resource for ${name}`);
        return added.replace('resource-item-', '');
      };

      // 1) Insufficient rights chat (-1009991001) -> REJECTED
      const insuffResId = await registerAndGetId('Insufficient Rights Chat', '-1009991001');
      await setupPage.selectOptionWhenPresent('[data-testid="resource-stepup-action-select"]', 'CR-01.resource.control.verify.v1');
      await setupPage.selectOptionWhenPresent('[data-testid="resource-stepup-target-select"]', insuffResId);
      await setupPage.completeStepUp('resource-stepup');
      await setupPage.clickWhenEnabled(`[data-testid="resource-verify-btn-${insuffResId}"]`);
      await setupPage.waitForCondition(
        `(() => { const t = document.querySelector('[data-testid="resource-state-badge-${insuffResId}"]')?.textContent || ''; const b = document.querySelector('[data-testid="resources-refresh-btn"]'); return /REJECTED|Отклон/i.test(t) && Boolean(b && !b.disabled); })()`,
        'insufficient resource rejected',
      );

      // 2) Unknown observation chat (-1008881001) -> UNKNOWN
      const unkResId = await registerAndGetId('Unknown Observation Chat', '-1008881001');
      await setupPage.selectOptionWhenPresent('[data-testid="resource-stepup-action-select"]', 'CR-01.resource.control.verify.v1');
      await setupPage.selectOptionWhenPresent('[data-testid="resource-stepup-target-select"]', unkResId);
      await setupPage.completeStepUp('resource-stepup');
      await setupPage.clickWhenEnabled(`[data-testid="resource-verify-btn-${unkResId}"]`);
      await setupPage.waitForCondition(
        `(() => { const t = document.querySelector('[data-testid="resource-state-badge-${unkResId}"]')?.textContent || ''; const b = document.querySelector('[data-testid="resources-refresh-btn"]'); return /UNKNOWN|Неизвест/i.test(t) && Boolean(b && !b.disabled); })()`,
        'unknown resource observation',
      );

      // 3) Sufficient chat (-1002601001) -> VERIFIED + CAS rename
      const goodResId = await registerAndGetId('Primary Verified Chat', '-1002601001');
      await setupPage.selectOptionWhenPresent('[data-testid="resource-stepup-action-select"]', 'CR-01.resource.control.verify.v1');
      await setupPage.selectOptionWhenPresent('[data-testid="resource-stepup-target-select"]', goodResId);
      await setupPage.completeStepUp('resource-stepup');
      await setupPage.clickWhenEnabled(`[data-testid="resource-verify-btn-${goodResId}"]`);
      await setupPage.waitForCondition(
        `(() => { const t = document.querySelector('[data-testid="resource-state-badge-${goodResId}"]')?.textContent || ''; const b = document.querySelector('[data-testid="resources-refresh-btn"]'); return /VERIFIED|Подтверж/i.test(t) && Boolean(b && !b.disabled); })()`,
        'sufficient resource verified',
      );

      setStep('C07_RESOURCE_RENAME');
      await setupPage.fillInput(`[data-testid="resource-rename-input-${goodResId}"]`, 'Primary Verified Chat v2');
      await setupPage.selectOptionWhenPresent('[data-testid="resource-stepup-action-select"]', 'CR-01.resource.update.v1');
      await setupPage.selectOptionWhenPresent('[data-testid="resource-stepup-target-select"]', goodResId);
      await setupPage.completeStepUp('resource-stepup');
      await setupPage.clickWhenEnabled(`[data-testid="resource-update-btn-${goodResId}"]`);
      await setupPage.waitForCondition(
        `(() => { const t = document.querySelector('[data-testid="resource-item-${goodResId}"]')?.textContent || ''; const b = document.querySelector('[data-testid="resources-refresh-btn"]'); return t.includes('Primary Verified Chat v2') && Boolean(b && !b.disabled); })()`,
        'resource renamed via CAS',
      );
      await setupPage.captureScreenshot('09_resources_rights.png', 320, 320);
      console.log('DEV26_CRITERION_07=PASS');

      // --- C06: Bot Binding Stage -> Activate -> Global Bot Uniqueness Conflict (409) ---
      setStep('C06_BINDING_STAGE');
      await setupPage.clickWhenEnabled('[data-testid="setup-tab-binding"]');
      await setupPage.waitForSelector('[data-testid="binding-panel"]');
      await setupPage.selectFirstNonEmptyOption('[data-testid="binding-receipt-select"]');
      await setupPage.selectOptionWhenPresent('[data-testid="binding-resource-select"]', goodResId);
      await setupPage.selectOptionWhenPresent('[data-testid="binding-stepup-action-select"]', 'CR-01.binding.stage.v1');
      await setupPage.completeStepUp('binding-stepup');
      await setupPage.clickWhenEnabled('[data-testid="binding-stage-btn"]');
      await setupPage.waitForSelector('[data-testid="binding-action-success"]');
      await setupPage.waitForSelector('[data-testid="binding-list"] [data-testid^="binding-card-"]');

      const bindingId = await setupPage.evalJs(`(() => {
        const card = document.querySelector('[data-testid^="binding-card-"]');
        return card ? (card.getAttribute('data-testid') || '').replace('binding-card-', '') : '';
      })()`);
      assert(Boolean(bindingId), 'C06_BINDING_STAGE missing staged binding ID');
      await setupPage.captureScreenshot('07_binding_staged.png', 320, 320);

      setStep('C06_BINDING_ACTIVATE');
      await setupPage.selectOptionWhenPresent('[data-testid="binding-stepup-action-select"]', 'CR-01.binding.activate.v1');
      await setupPage.selectOptionWhenPresent('[data-testid="binding-stepup-target-select"]', bindingId);
      await setupPage.completeStepUp('binding-stepup');
      await setupPage.clickWhenEnabled(`[data-testid="binding-activate-btn-${bindingId}"]`);
      await setupPage.waitForCondition(
        `(() => { const b = document.querySelector('[data-testid="binding-state-badge-${bindingId}"]')?.textContent || ''; return /ACTIVE|Актив/i.test(b); })()`,
        'binding activated',
      );
      await setupPage.captureScreenshot('08_binding_active.png', 320, 320);

      // Verify global bot uniqueness: proj-gamma cannot co-activate same bot-syn-900001 -> 409
      setStep('C06_UNIQUENESS');
      const gammaScope = { kind: 'TENANT', tenant_id: 'proj-gamma' };
      const gRegProof = await mintDirectStepUpProof(setupPage, gammaScope, 'CR-01.resource.register.v1');
      const gReg = await setupPage.browserContractCall('CR-01.resource.register.v1', {
        request_id: randId('req'),
        idempotency_key: randId('idem'),
        expected_version: 1,
        scope: gammaScope,
        input: { community_id: 'comm-gamma', name: 'Gamma Verified Chat', resource_type: 'GROUP', provider_chat_id: '-1002601002' },
        security_references: { proof_id: gRegProof },
      });
      assert(gReg.status === 200 && gReg.json?.result?.resource_id, `C06_UNIQUENESS gamma reg failed: ${gReg.status}`);
      const gResId = gReg.json.result.resource_id;

      const gVerProof = await mintDirectStepUpProof(setupPage, gammaScope, 'CR-01.resource.control.verify.v1', gResId);
      const gVer = await setupPage.browserContractCall('CR-01.resource.control.verify.v1', {
        request_id: randId('req'),
        idempotency_key: randId('idem'),
        expected_version: 1,
        scope: gammaScope,
        input: { resource_id: gResId, provider_chat_id: '-1002601002' },
        security_references: { proof_id: gVerProof },
      });
      assert(gVer.status === 200 && gVer.json?.result?.evidence_id, `C06_UNIQUENESS gamma verify failed: ${gVer.status}`);

      const gCustProof = await mintDirectStepUpProof(setupPage, gammaScope, 'CR-01.custody.intake.v1', gResId);
      const gCust = await setupPage.browserContractCall('CR-01.custody.intake.v1', {
        request_id: randId('req'),
        idempotency_key: randId('idem'),
        expected_version: 1,
        scope: gammaScope,
        input: {
          resource_id: gResId,
          intent_id: randId('ci'),
          control_evidence_id: gVer.json.result.evidence_id,
          expected_binding_version: 1,
          token: synthToken('bot-900001-primary'),
          purpose: 'STAGE',
          binding_id: 'bind-gamma-dup',
          expected_credential_epoch: 1,
        },
        security_references: { proof_id: gCustProof },
      });
      assert(gCust.status === 200 && gCust.json?.result?.custody_receipt_id, `C06_UNIQUENESS gamma custody failed: ${gCust.status}`);

      const gStageProof = await mintDirectStepUpProof(setupPage, gammaScope, 'CR-01.binding.stage.v1');
      const gStage = await setupPage.browserContractCall('CR-01.binding.stage.v1', {
        request_id: randId('req'),
        idempotency_key: randId('idem'),
        expected_version: 1,
        scope: gammaScope,
        input: { resource_id: gResId, custody_receipt_id: gCust.json.result.custody_receipt_id },
        security_references: { proof_id: gStageProof },
      });
      assert(gStage.status === 200 && gStage.json?.result?.binding_id, `C06_UNIQUENESS gamma stage failed: ${gStage.status}`);

      const gActProof = await mintDirectStepUpProof(
        setupPage,
        gammaScope,
        'CR-01.binding.activate.v1',
        gStage.json.result.binding_id,
      );
      const gAct = await setupPage.browserContractCall('CR-01.binding.activate.v1', {
        request_id: randId('req'),
        idempotency_key: randId('idem'),
        expected_version: 1,
        scope: gammaScope,
        input: {
          binding_id: gStage.json.result.binding_id,
          verification_id: gVer.json.result.evidence_id,
          intent: 'BINDING',
        },
        security_references: { proof_id: gActProof },
      });
      assert(
        gAct.status === 409,
        `C06_UNIQUENESS co-activating same bot in proj-gamma expected 409, got ${gAct.status}`,
      );
      console.log('DEV26_CRITERION_06=PASS');

      // --- C08 Part 1: Rotation -> Dual-Approval Transfer -> Disconnect ---
      setStep('C08_ROTATE');
      await setupPage.clickWhenEnabled('[data-testid="setup-tab-custody"]');
      await setupPage.waitForSelector('[data-testid="custody-panel"]');
      await setupPage.selectOption('[data-testid="custody-purpose-select"]', 'ROTATE');
      await setupPage.completeStepUp('custody-stepup');
      await setupPage.fillInput('[data-testid="custody-token-input"]', synthToken('bot-900001-rotated'));
      await setupPage.clickWhenEnabled('[data-testid="custody-submit-btn"]');
      await setupPage.waitForSelector('[data-testid="custody-intake-success"]');
      assert((await setupPage.valueOf('[data-testid="custody-token-input"]')) === '', 'C08_ROTATE token input not cleared');

      await setupPage.clickWhenEnabled('[data-testid="setup-tab-lifecycle"]');
      await setupPage.waitForSelector('[data-testid="lifecycle-panel"]');
      await setupPage.waitForCondition(
        `(() => { const s = document.querySelector('[data-testid="rotate-receipt-select"]'); return Boolean(s && [...s.options].some(o => o.value && !o.disabled)); })()`,
        'usable ROTATE receipt loaded',
      );
      await setupPage.selectOption('[data-testid="lifecycle-binding-select"]', bindingId);
      await setupPage.selectFirstNonEmptyOption('[data-testid="rotate-receipt-select"]');
      await setupPage.completeStepUp('rotate-stepup');
      await setupPage.clickWhenEnabled('[data-testid="rotate-submit-btn"]');
      await setupPage.waitForSelector('[data-testid="rotate-result-card"]');
      await setupPage.captureScreenshot('10_rotation_confirmation.png', 320, 320);

      // --- B26-02 Live Core Intent-Bound Assurance Verification (on ACTIVE binding & live resources, zero state mutation) ---
      {
        setStep('B26_02_INTENT_BOUND');
        const alphaScope = { kind: 'TENANT', tenant_id: 'proj-alpha' };

        // Read live versions of ACTIVE bindingId and goodResId so CAS checks pass and B26-02 proof guards execute directly.
        const liveBindRead = await setupPage.browserContractCall(
          'CR-01.binding.read.v1',
          { request_id: randId('req'), scope: alphaScope, input: { binding_id: bindingId } },
          { includeCsrf: false },
        );
        assert(
          liveBindRead.status === 200 && liveBindRead.json?.result?.binding_state === 'ACTIVE',
          `B26_02_INTENT_BOUND live binding read failed: ${liveBindRead.status}`,
        );
        const activeBindVer = Number(liveBindRead.json.result.version);

        const liveResRead = await setupPage.browserContractCall(
          'CR-01.resource.read.v1',
          { request_id: randId('req'), scope: alphaScope, input: { resource_id: goodResId } },
          { includeCsrf: false },
        );
        assert(
          liveResRead.status === 200 && Number(liveResRead.json?.result?.version) >= 1,
          `B26_02_INTENT_BOUND live resource read failed: ${liveResRead.status}`,
        );
        const goodResVer = Number(liveResRead.json.result.version);

        // 1) Cross-command proof replay: proof minted for CR-01.resource.register.v1 -> CR-01.binding.disconnect.v1 MUST return 403
        const regProof = await mintDirectStepUpProof(setupPage, alphaScope, 'CR-01.resource.register.v1');
        const crossCmdRes = await setupPage.browserContractCall('CR-01.binding.disconnect.v1', {
          request_id: randId('req'),
          idempotency_key: randId('idem'),
          expected_version: activeBindVer,
          scope: alphaScope,
          input: { binding_id: bindingId },
          security_references: { proof_id: regProof },
        });
        assert(
          crossCmdRes.status === 403,
          `B26_02_INTENT_BOUND cross-command replay expected 403, got ${crossCmdRes.status}`,
        );

        // 2) Cross-target proof replay: proof for CR-01.resource.update.v1 targeting res-alpha-1 -> goodResId MUST return 403
        const wrongTargetProof = await mintDirectStepUpProof(
          setupPage,
          alphaScope,
          'CR-01.resource.update.v1',
          'res-alpha-1',
        );
        const crossTargetRes = await setupPage.browserContractCall('CR-01.resource.update.v1', {
          request_id: randId('req'),
          idempotency_key: randId('idem'),
          expected_version: goodResVer,
          scope: alphaScope,
          input: { intent: 'CONFIGURE', resource_id: goodResId, name: 'Should Be Rejected' },
          security_references: { proof_id: wrongTargetProof },
        });
        assert(
          crossTargetRes.status === 403,
          `B26_02_INTENT_BOUND cross-target replay expected 403, got ${crossTargetRes.status}`,
        );

        // 3) Scope tamper: start in proj-alpha -> complete in proj-gamma MUST return 403; complete in proj-alpha -> establish in proj-gamma MUST return 403
        const scopeStart = await setupPage.browserContractCall('CR-14.assurance.browser.start.v1', {
          request_id: randId('req'),
          scope: alphaScope,
          input: {
            intent_id: randId('intent'),
            challenge_id: randId('ch'),
            intent_command_id: 'CR-01.resource.register.v1',
          },
          idempotency_key: randId('idem'),
          expected_version: 1,
        });
        assert(
          scopeStart.status === 200 && scopeStart.json?.result?.authorization_url,
          `B26_02_INTENT_BOUND scope tamper start failed: ${scopeStart.status}`,
        );
        const scopeParsed = new URL(scopeStart.json.result.authorization_url, setupPage.baseUrl);
        const scopeHandoffInput = {
          handoff_id: scopeParsed.searchParams.get('handoff_id') || scopeStart.json.result.reference_id,
          state_nonce: scopeParsed.searchParams.get('state_nonce') || '',
          browser_receipt_id: scopeParsed.searchParams.get('browser_receipt_id') || '',
        };
        const badScopeComp = await setupPage.browserContractCall('CR-14.assurance.browser.complete.v1', {
          request_id: randId('req'),
          scope: gammaScope,
          input: scopeHandoffInput,
          idempotency_key: randId('idem'),
          expected_version: Number(scopeStart.json.result.version || 1),
        });
        assert(
          badScopeComp.status === 403,
          `B26_02_INTENT_BOUND cross-scope browser.complete expected 403, got ${badScopeComp.status}`,
        );

        const okScopeComp = await setupPage.browserContractCall('CR-14.assurance.browser.complete.v1', {
          request_id: randId('req'),
          scope: alphaScope,
          input: scopeHandoffInput,
          idempotency_key: randId('idem'),
          expected_version: Number(scopeStart.json.result.version || 1),
        });
        assert(
          okScopeComp.status === 200 && okScopeComp.json?.result?.factor_receipt_id,
          `B26_02_INTENT_BOUND valid alpha complete failed: ${okScopeComp.status}`,
        );
        const badScopeEst = await setupPage.browserContractCall('CR-14.assurance.establish.v1', {
          request_id: randId('req'),
          scope: gammaScope,
          input: {
            challenge_id: okScopeComp.json.result.challenge_id,
            factor_receipt_id: okScopeComp.json.result.factor_receipt_id,
            intent_command_id: 'CR-01.resource.register.v1',
            require_approval: false,
          },
          idempotency_key: randId('idem'),
          expected_version: 1,
        });
        assert(
          badScopeEst.status === 403,
          `B26_02_INTENT_BOUND cross-scope establish expected 403, got ${badScopeEst.status}`,
        );

        // 4) Command tamper: start + complete for CR-01.resource.register.v1 -> establish for CR-01.binding.disconnect.v1 MUST return 403
        const cmdStart = await setupPage.browserContractCall('CR-14.assurance.browser.start.v1', {
          request_id: randId('req'),
          scope: alphaScope,
          input: {
            intent_id: randId('intent'),
            challenge_id: randId('ch'),
            intent_command_id: 'CR-01.resource.register.v1',
          },
          idempotency_key: randId('idem'),
          expected_version: 1,
        });
        assert(cmdStart.status === 200 && cmdStart.json?.result?.authorization_url, `B26_02_INTENT_BOUND cmd tamper start failed: ${cmdStart.status}`);
        const cmdParsed = new URL(cmdStart.json.result.authorization_url, setupPage.baseUrl);
        const cmdComp = await setupPage.browserContractCall('CR-14.assurance.browser.complete.v1', {
          request_id: randId('req'),
          scope: alphaScope,
          input: {
            handoff_id: cmdParsed.searchParams.get('handoff_id') || cmdStart.json.result.reference_id,
            state_nonce: cmdParsed.searchParams.get('state_nonce') || '',
            browser_receipt_id: cmdParsed.searchParams.get('browser_receipt_id') || '',
          },
          idempotency_key: randId('idem'),
          expected_version: Number(cmdStart.json.result.version || 1),
        });
        assert(cmdComp.status === 200 && cmdComp.json?.result?.factor_receipt_id, `B26_02_INTENT_BOUND cmd tamper complete failed: ${cmdComp.status}`);
        const badCmdEst = await setupPage.browserContractCall('CR-14.assurance.establish.v1', {
          request_id: randId('req'),
          scope: alphaScope,
          input: {
            challenge_id: cmdComp.json.result.challenge_id,
            factor_receipt_id: cmdComp.json.result.factor_receipt_id,
            intent_command_id: 'CR-01.binding.disconnect.v1',
            require_approval: false,
          },
          idempotency_key: randId('idem'),
          expected_version: 1,
        });
        assert(
          badCmdEst.status === 403,
          `B26_02_INTENT_BOUND command tamper establish expected 403, got ${badCmdEst.status}`,
        );

        // 5) Server approval policy: client require_approval=false on transfer MUST still return PENDING/APPROVE, and transfer without approval_ids MUST fail 403
        const trStart = await setupPage.browserContractCall('CR-14.assurance.browser.start.v1', {
          request_id: randId('req'),
          scope: alphaScope,
          input: {
            intent_id: randId('intent'),
            challenge_id: randId('ch'),
            intent_command_id: 'CR-01.binding.transfer.v1',
            intent_target_id: bindingId,
          },
          idempotency_key: randId('idem'),
          expected_version: 1,
        });
        assert(trStart.status === 200 && trStart.json?.result?.authorization_url, `B26_02_INTENT_BOUND transfer policy start failed: ${trStart.status}`);
        const trParsed = new URL(trStart.json.result.authorization_url, setupPage.baseUrl);
        const trComp = await setupPage.browserContractCall('CR-14.assurance.browser.complete.v1', {
          request_id: randId('req'),
          scope: alphaScope,
          input: {
            handoff_id: trParsed.searchParams.get('handoff_id') || trStart.json.result.reference_id,
            state_nonce: trParsed.searchParams.get('state_nonce') || '',
            browser_receipt_id: trParsed.searchParams.get('browser_receipt_id') || '',
          },
          idempotency_key: randId('idem'),
          expected_version: Number(trStart.json.result.version || 1),
        });
        assert(trComp.status === 200 && trComp.json?.result?.factor_receipt_id, `B26_02_INTENT_BOUND transfer policy complete failed: ${trComp.status}`);
        const trEst = await setupPage.browserContractCall('CR-14.assurance.establish.v1', {
          request_id: randId('req'),
          scope: alphaScope,
          input: {
            challenge_id: trComp.json.result.challenge_id,
            factor_receipt_id: trComp.json.result.factor_receipt_id,
            intent_command_id: 'CR-01.binding.transfer.v1',
            intent_target_id: bindingId,
            require_approval: false,
          },
          idempotency_key: randId('idem'),
          expected_version: 1,
        });
        assert(
          trEst.status === 200
            && trEst.json?.result?.reference_id
            && trEst.json?.result?.approval_status === 'PENDING'
            && trEst.json?.result?.next_action === 'APPROVE',
          `B26_02_INTENT_BOUND transfer policy override failed: status=${trEst.status} approval_status=${trEst.json?.result?.approval_status} next_action=${trEst.json?.result?.next_action}`,
        );
        const trNoAppr = await setupPage.browserContractCall('CR-01.binding.transfer.v1', {
          request_id: randId('req'),
          idempotency_key: randId('idem'),
          expected_version: activeBindVer,
          scope: alphaScope,
          input: { binding_id: bindingId, target_tenant_id: 'proj-gamma' },
          security_references: { proof_id: trEst.json.result.reference_id },
        });
        assert(
          trNoAppr.status === 403,
          `B26_02_INTENT_BOUND transfer without approval_ids expected 403, got ${trNoAppr.status}`,
        );
        console.log('DEV26_B26_02_INTENT_BOUND=PASS');
      }

      // Dual-approval transfer to proj-gamma using independent approver context
      setStep('C08_TRANSFER');
      await setupPage.selectOption('[data-testid="transfer-target-select"]', 'proj-gamma');
      await setupPage.clickWhenEnabled('[data-testid="transfer-stepup-start-btn"]');
      await setupPage.waitForSelector('[data-testid="transfer-stepup-approval-id"]');
      const tIntentId = await setupPage.textOf('[data-testid="transfer-stepup-intent-id"]');
      const tApprovalId = await setupPage.textOf('[data-testid="transfer-stepup-approval-id"]');
      assert(Boolean(tIntentId && tApprovalId), 'C08_TRANSFER missing intentId or approvalId');

      const approverPage = await browser.newIsolatedPage(opts.baseUrl, opts.screenshotDir, { width: 390, height: 844 });
      try {
        await approverPage.loginPersona('approver', 'home-owner');
        const apprRes = await approverPage.browserContractCall('CR-14.assurance.approve.v1', {
          request_id: randId('req'),
          idempotency_key: randId('idem'),
          expected_version: 1,
          scope: { kind: 'TENANT', tenant_id: 'proj-alpha' },
          input: { intent_id: tIntentId, decision: 'APPROVE', approval_id: tApprovalId },
        });
        assert(
          apprRes.status === 200 && apprRes.json?.result?.state === 'APPROVED',
          `C08_TRANSFER approver decision failed: ${apprRes.status}`,
        );
      } finally {
        await approverPage.close();
      }

      await setupPage.clickWhenEnabled('[data-testid="transfer-stepup-check-approval-btn"]');
      await setupPage.clickWhenEnabled('[data-testid="transfer-submit-btn"]');
      await setupPage.waitForSelector('[data-testid="transfer-result-card"]');
      await setupPage.waitForSelector('[data-testid="lifecycle-external-unknown-badge"]');
      await setupPage.captureScreenshot('11_transfer_confirmation.png', 320, 320);

      // Disconnect transferred active binding on proj-gamma via SafeDialog
      setStep('C08_DISCONNECT');
      await setupPage.selectOption('[data-testid="context-selector"]', 'proj-gamma');
      await sleep(250);
      await setupPage.clickWhenEnabled('[data-testid="setup-refresh-btn"]');
      await setupPage.waitForCondition(
        `(() => { const s = document.querySelector('[data-testid="lifecycle-binding-select"]'); return Boolean(s && [...s.options].some(o => /ACTIVE|Актив/i.test(o.textContent || ''))); })()`,
        'transferred active binding visible in proj-gamma',
      );
      const gammaBindingId = await setupPage.selectFirstNonEmptyOption(
        '[data-testid="lifecycle-binding-select"]',
        `(v, txt) => /ACTIVE|Актив/i.test(txt)`,
      );
      await setupPage.clickWhenEnabled('[data-testid="disconnect-open-btn"]');
      await setupPage.completeStepUp('disconnect-stepup');
      await setupPage.clickWhenEnabled('[data-testid="disconnect-confirm-btn"]');
      await setupPage.waitForSelector('[data-testid="disconnect-result-card"]');
      await setupPage.captureScreenshot('12_binding_disconnected.png', 320, 320);

      // Save durable owner cookies & IDs for Phase 2 (after Core SIGTERM restart)
      const ownerCookies = await setupPage.getCookies();
      const sCookie = ownerCookies.find((c) => c.name === 'genezis_session');
      const cCookie = ownerCookies.find((c) => c.name === 'genezis_csrf');
      assert(sCookie && cCookie, 'C08_STATE owner cookies missing');
      persistedOwnerState = {
        sessionCookie: sCookie.value,
        csrfCookie: cCookie.value,
        bootProjectId,
        gammaBindingId,
      };

      // --- C09 Part 1: Owner WITHOUT diagnostics.read -> fail-closed 403 (`diagnostics-denied`) ---
      setStep('C09_DENIED');
      await setupPage.selectOption('[data-testid="context-selector"]', 'proj-alpha');
      await sleep(150);
      await setupPage.clickWhenEnabled('[data-testid="nav-diagnostics"]');
      await setupPage.waitForSelector('[data-testid="diagnostics-view"]');
      await setupPage.waitForSelector('[data-testid="diagnostics-denied"]');
      await setupPage.waitForSelector('[data-testid="diagnostics-correlation-id"]');
      await setupPage.assertCleanRuntime('C05_09_SETUP');
      await setupPage.assertNoSecretLeaks('C05_09_SETUP');
    } finally {
      await setupPage.close();
    }
  }

  // --- C09 Part 2: owner_with_diag reads redacted operations + detail + cross-tenant 403 ---
  {
    setStep('C09_SCOPED');
    const diagPage = await browser.newIsolatedPage(opts.baseUrl, opts.screenshotDir, { width: 390, height: 844 });
    try {
      await diagPage.loginPersona('owner_with_diag', 'home-owner');
      await diagPage.clickWhenEnabled('[data-testid="nav-diagnostics"]');
      await diagPage.waitForSelector('[data-testid="diagnostics-view"]');
      await diagPage.waitForSelector('[data-testid="diagnostics-operations-list"]');
      await diagPage.waitForSelector('[data-testid^="diagnostics-op-row-"]');
      await diagPage.clickWhenEnabled('[data-testid^="diagnostics-op-row-"]');
      await diagPage.waitForSelector('[data-testid="diagnostics-op-detail"]');
      await diagPage.waitForSelector('[data-testid="diagnostics-op-detail-correlation-id"]');

      const crossDiag = await diagPage.browserContractCall(
        'CR-10.diagnostics.read.v1',
        { request_id: randId('req'), scope: { kind: 'TENANT', tenant_id: 'proj-beta' }, input: {} },
        { includeCsrf: false },
      );
      assert(crossDiag.status === 403, `C09_CROSS_TENANT proj-beta diagnostics expected 403, got ${crossDiag.status}`);

      await diagPage.assertNoSecretLeaks('C09_SCOPED');
      await diagPage.assertCleanRuntime('C09_SCOPED');
      await diagPage.captureScreenshot('13_diagnostics_scoped.png', 320, 320);
    } finally {
      await diagPage.close();
    }
    console.log('DEV26_CRITERION_09=PASS');
  }

  assert(persistedOwnerState, 'C08_STATE missing persisted state for Phase 2');
  fs.mkdirSync(path.dirname(opts.stateFile), { recursive: true });
  fs.writeFileSync(opts.stateFile, JSON.stringify(persistedOwnerState), { mode: 0o600 });
}

async function runPhase2(browser, opts) {
  setStep('C08_RESTART');
  assert(fs.existsSync(opts.stateFile), 'C08_RESTART Phase 2 requires state file from Phase 1');
  const persisted = JSON.parse(fs.readFileSync(opts.stateFile, 'utf8'));
  assert(persisted.sessionCookie && persisted.csrfCookie, 'C08_RESTART missing saved cookies');

  // =========================================================================
  // CRITERION 08 Part 2: Verify Durable Persistence Across Real Core SIGTERM Restart
  // =========================================================================
  const page = await browser.newIsolatedPage(opts.baseUrl, opts.screenshotDir, { width: 390, height: 844 });
  try {
    await page.send('Network.setCookie', {
      url: opts.baseUrl,
      name: 'genezis_session',
      value: persisted.sessionCookie,
      path: '/',
      httpOnly: true,
      sameSite: 'Strict',
    });
    await page.send('Network.setCookie', {
      url: opts.baseUrl,
      name: 'genezis_csrf',
      value: persisted.csrfCookie,
      path: '/',
      httpOnly: false,
      sameSite: 'Strict',
    });

    await page.navigate('/app/setup');
    await page.waitForSelector('[data-testid="setup-view"]');

    // Confirm disconnected binding in proj-gamma persisted as DISABLED across Core restart
    const gammaList = await page.browserContractCall(
      'CR-01.binding.list.v1',
      { request_id: randId('req'), scope: { kind: 'TENANT', tenant_id: 'proj-gamma' }, input: {} },
      { includeCsrf: false },
    );
    assert(gammaList.status === 200, `C08_RESTART proj-gamma binding.list expected 200, got ${gammaList.status}`);
    const disBind = (gammaList.json?.result?.items || []).find((b) => b.binding_id === persisted.gammaBindingId);
    assert(
      disBind && disBind.binding_state === 'DISABLED',
      `C08_RESTART expected DISABLED binding ${persisted.gammaBindingId}, got ${JSON.stringify(disBind)}`,
    );

    // Confirm custody receipts & verified resources persisted in proj-alpha
    const alphaCust = await page.browserContractCall(
      'CR-01.custody.status.v1',
      { request_id: randId('req'), scope: { kind: 'TENANT', tenant_id: 'proj-alpha' }, input: {} },
      { includeCsrf: false },
    );
    assert(
      alphaCust.status === 200 && (alphaCust.json?.result?.receipts || []).length >= 2,
      `C08_RESTART expected >= 2 persisted custody receipts in proj-alpha`,
    );
    console.log('DEV26_CRITERION_08=PASS');

    // =========================================================================
    // CRITERION 10: RU/EN Switch (16_english_management.png), nav-back, UI States,
    //               320px Visual Fixes (14_mobile_320px.png), 1280px Keyboard/Dialog/Motion (15_desktop_responsive.png),
    //               All 16 PNGs Verified & Zero Leaks
    // =========================================================================
    setStep('C10_EN_SWITCH');
    await page.clickWhenEnabled('[data-testid="lang-quick-toggle"]');
    await page.waitForCondition(`document.documentElement.lang === 'en'`, 'switched to EN');
    await page.waitForSelector('[data-testid="setup-view"]');
    await page.assertNoRawI18nKeys('C10_EN');
    const enHeading = await page.textOf('h1');
    assert(enHeading && !/[А-Яа-яЁё]/.test(enHeading), `C10_EN heading leaked Russian: ${enHeading}`);
    await page.captureScreenshot('16_english_management.png', 320, 320);

    // Verify nav-back works cleanly across management routes
    setStep('C10_BACK_NAV');
    await page.clickWhenEnabled('[data-testid="nav-team"]');
    await page.waitForSelector('[data-testid="team-view"]');
    await page.clickWhenEnabled('[data-testid="nav-back"]');
    await page.waitForCondition(
      `window.location.pathname === '/app/setup' && document.querySelector('[data-testid="setup-view"]') !== null`,
      'nav-back returned to /app/setup',
    );

    // 320x640 narrow mobile layout + DEV-25 visual fixes (non-wrapping Back + readable full project title) + 14_mobile_320px.png
    setStep('C10_320PX');
    await page.setViewport(320, 640);
    await sleep(120);
    await page.assertNoHorizontalOverflow('C10_320PX');
    await page.assertTouchTargets('C10_320PX');
    const backMetrics = await page.evalJs(`(() => {
      const b = document.querySelector('[data-testid="nav-back"]');
      if (!b) return null;
      const r = b.getBoundingClientRect();
      return { h: Math.round(r.height), w: Math.round(r.width) };
    })()`);
    assert(
      backMetrics && backMetrics.h <= 52,
      `C10_320PX nav-back wrapped vertically (height=${backMetrics?.h}px > 52px)`,
    );
    const fullProjSummary = await page.textOf('[data-testid="context-selected-full"]');
    assert(Boolean(fullProjSummary && fullProjSummary.length >= 6), 'C10_320PX context-selected-full readable project title missing');
    await page.captureScreenshot('14_mobile_320px.png', 320, 320);

    // 1280x800 desktop layout + Tab keyboard traversal + SafeDialog Escape restore + OS prefers-reduced-motion + 15_desktop_responsive.png
    setStep('C10_DESKTOP_A11Y');
    await page.setViewport(1280, 800);
    await page.clickWhenEnabled('[data-testid="nav-home"]');
    await page.waitForSelector('[data-testid="home-owner"]');
    await page.waitForGone('[data-testid="state-loading"]');
    await page.assertNoHorizontalOverflow('C10_1280PX');

    // Keyboard Tab traversal (>= 3 distinct interactive elements)
    await page.evalJs(`document.querySelector('[data-testid="lang-quick-toggle"]').focus()`);
    const tabSeen = new Set();
    for (let i = 0; i < 4; i += 1) {
      await page.send('Input.dispatchKeyEvent', { type: 'keyDown', key: 'Tab', code: 'Tab', windowsVirtualKeyCode: 9, nativeVirtualKeyCode: 9 });
      await page.send('Input.dispatchKeyEvent', { type: 'keyUp', key: 'Tab', code: 'Tab', windowsVirtualKeyCode: 9, nativeVirtualKeyCode: 9 });
      await sleep(40);
      const info = await page.evalJs(`(() => {
        const el = document.activeElement;
        return el ? el.tagName + '|' + (el.getAttribute('data-testid') || el.id || '') : 'NONE';
      })()`);
      assert(!info.startsWith('BODY|') && !info.startsWith('HTML|') && info !== 'NONE', `C10_TAB lost focus: ${info}`);
      tabSeen.add(info);
    }
    assert(tabSeen.size >= 3, `C10_TAB expected >= 3 distinct elements, got ${tabSeen.size}`);

    // SafeDialog Escape focus restoration
    const trigSel = '[data-testid="action-trigger-CR-09.rule.publish.v1"]';
    await page.waitForSelector(trigSel);
    await page.evalJs(`document.querySelector(${JSON.stringify(trigSel)}).focus()`);
    await page.clickWhenEnabled(trigSel);
    await page.waitForSelector('[data-testid="guarded-action-dialog"]');
    await page.send('Input.dispatchKeyEvent', { type: 'keyDown', key: 'Escape', code: 'Escape', windowsVirtualKeyCode: 27, nativeVirtualKeyCode: 27 });
    await page.send('Input.dispatchKeyEvent', { type: 'keyUp', key: 'Escape', code: 'Escape', windowsVirtualKeyCode: 27, nativeVirtualKeyCode: 27 });
    await page.waitForGone('[data-testid="guarded-action-dialog"]');
    await page.waitForCondition(
      `document.activeElement?.getAttribute('data-testid') === 'action-trigger-CR-09.rule.publish.v1'`,
      'C10_DIALOG Escape focus restore',
      5_000,
    );

    // OS prefers-reduced-motion emulation
    await page.send('Emulation.setEmulatedMedia', { features: [{ name: 'prefers-reduced-motion', value: 'reduce' }] });
    await page.waitForCondition(`document.documentElement.dataset.reducedMotion === 'true'`, 'C10_MOTION reduce');
    await page.send('Emulation.setEmulatedMedia', { features: [{ name: 'prefers-reduced-motion', value: 'no-preference' }] });
    await page.waitForCondition(`document.documentElement.dataset.reducedMotion === 'false'`, 'C10_MOTION reset');

    await page.captureScreenshot('15_desktop_responsive.png', 1200, 600);
    await page.assertNoSecretLeaks('C10_FINAL');
    await page.assertCleanRuntime('C10_FINAL');
  } finally {
    await page.close();
  }

  // Verify EMPTY, ERROR, UNKNOWN, OFFLINE_LIMITED UI states in isolated page
  setStep('C10_STATES');
  const stPage = await browser.newIsolatedPage(opts.baseUrl, opts.screenshotDir, { width: 390, height: 844 });
  try {
    await stPage.navigate('/app/applicant');
    await stPage.waitForSelector('[data-testid="state-empty"]');
    await stPage.loginPersona('member', 'home-member');
    await stPage.waitForSelector('[data-testid="state-ready"]');

    stPage.allowExpectedNetworkErrors = true;
    await stPage.send('Fetch.enable', {
      patterns: [{ urlPattern: '*/v2/contracts/CR-03.home.read.v1', requestStage: 'Request' }],
    });
    let mode = 'error503';
    const off = stPage.on('Fetch.requestPaused', async (ev) => {
      if (mode === 'error503') {
        const body = Buffer.from(JSON.stringify({ code: 'TEMPORARILY_UNAVAILABLE', correlation_id: 'corr-dev26-503', retryable: true })).toString('base64');
        await stPage.send('Fetch.fulfillRequest', { requestId: ev.requestId, responseCode: 503, responseHeaders: [{ name: 'Content-Type', value: 'application/json' }], body }).catch(() => {});
      } else {
        await stPage.send('Fetch.failRequest', { requestId: ev.requestId, errorReason: 'ConnectionReset' }).catch(() => {});
      }
    });
    await stPage.clickWhenEnabled('[data-testid="member-refresh-btn"]');
    await stPage.waitForSelector('[data-testid="state-error"]');
    mode = 'unknown';
    await stPage.clickWhenEnabled('[data-testid="state-retry-btn"]');
    await stPage.waitForSelector('[data-testid="state-unknown"]');
    off();
    await stPage.send('Fetch.disable');

    await stPage.send('Network.emulateNetworkConditions', { offline: true, latency: 0, downloadThroughput: 0, uploadThroughput: 0 });
    await stPage.evalJs(`window.dispatchEvent(new Event('offline'))`);
    await stPage.waitForCondition(`navigator.onLine === false`, 'offline flag');
    await stPage.clickWhenEnabled('[data-testid="member-refresh-btn"]');
    await stPage.waitForSelector('[data-testid="state-offline"]');
    await stPage.send('Network.emulateNetworkConditions', { offline: false, latency: 0, downloadThroughput: -1, uploadThroughput: -1 });
  } finally {
    await stPage.close();
  }

  // Final verification of all 16 PNGs on disk
  setStep('C10_PNGS');
  for (const spec of REQUIRED_SCREENSHOTS) {
    const fullPath = path.join(opts.screenshotDir, spec.name);
    assert(fs.existsSync(fullPath), `C10_PNGS missing screenshot: ${spec.name}`);
    const buf = fs.readFileSync(fullPath);
    verifyPngBuffer(buf, spec.name, spec.minW, spec.minH);
  }
  console.log('DEV26_CRITERION_10=PASS');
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
  const tokRegex = new RegExp(`(?:${['DEV14', 'TEST'].join('_')}|${['DEV26', 'TEST'].join('_')}):\\S+`, 'gi');
  const rawMsg = String(err && err.message ? err.message : err)
    .replace(tokRegex, '[REDACTED_TOKEN]')
    .replace(/\b\d{6,}:[A-Za-z0-9_-]{20,}\b/g, '[REDACTED_TG_TOKEN]')
    .replace(/postgres(?:ql)?:\/\/\S+/gi, '[REDACTED_DSN]')
    .replace(/genezis_session=[^;\s]+/gi, 'genezis_session=[REDACTED]')
    .replace(/genezis_csrf=[^;\s]+/gi, 'genezis_csrf=[REDACTED]');
  const hasTag = /^(?:ASSERTION_FAILED:\s*)?C\d{2}(?:_[A-Z0-9_]+)?\b/.test(rawMsg);
  const safeMsg = hasTag ? rawMsg : `${currentStepTag} ${rawMsg}`;
  console.error(`DEV26_BROWSER_FAIL: ${safeMsg}`);
  process.exit(1);
});
