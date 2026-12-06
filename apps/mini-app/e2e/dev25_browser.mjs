#!/usr/bin/env node
/**
 * DEV-25 Stream 9: Pure Node.js 22.14.0 ESM Headless Chromium CDP E2E Harness.
 *
 * ZERO external npm dependencies (uses only node:* built-ins + global WebSocket/fetch).
 * Drives real headless Chromium against live `genezis-core serve --mode all` over
 * loopback HTTP across two phases split by a real `genezis-core` SIGTERM restart:
 *   - Phase 1: C01, C02, C03, C04, C05, C06, C07 (Part 1), C08, C09 + PNGs 01..09
 *   - Phase 2: C07 (Part 2 post-restart persistence + CAS + reduced_motion), C10 + PNG 10
 *
 * Security / stdout hygiene:
 * - NEVER prints raw cookies, CSRF tokens, adapter secrets, DSNs, or private keys.
 * - All emitted markers are strictly safe ASCII lines:
 *     DEV25_BROWSER_VERSIONS node=... chrome=...
 *     DEV25_SCREENSHOT <name> bytes=<N> dims=<W>x<H> sha256=<HEX>
 *     DEV25_CRITERION_01=PASS .. DEV25_CRITERION_10=PASS
 */

import { spawn, spawnSync } from 'node:child_process';
import crypto from 'node:crypto';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';

const REQUIRED_SCREENSHOTS = [
  { name: '01_owner_mobile.png', minW: 320, minH: 320 },
  { name: '02_admin_mobile.png', minW: 320, minH: 320 },
  { name: '03_moderator_mobile.png', minW: 320, minH: 320 },
  { name: '04_member_mobile.png', minW: 320, minH: 320 },
  { name: '05_applicant_visitor_mobile.png', minW: 320, minH: 320 },
  { name: '06_ru_en_comparison.png', minW: 320, minH: 320 },
  { name: '07_mobile_320px.png', minW: 320, minH: 320 },
  { name: '08_desktop_responsive.png', minW: 1200, minH: 600 },
  { name: '09_ui_states_error_offline.png', minW: 320, minH: 320 },
  { name: '10_settings_reduced_motion.png', minW: 320, minH: 320 },
];

const PNG_MAGIC = Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]);

function parseArgs(argv) {
  const opts = {
    phase: null,
    baseUrl: null,
    adapterSecretFile: null,
    screenshotDir: null,
    stateFile: null,
    chromeBin: process.env.DEV25_CHROME_BIN || null,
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
  if (!opts.baseUrl) {
    throw new Error('--base-url is required');
  }
  if (!opts.adapterSecretFile) {
    throw new Error('--adapter-secret-file is required');
  }
  if (!opts.screenshotDir) {
    throw new Error('--screenshot-dir is required');
  }
  if (!opts.stateFile) {
    throw new Error('--state-file is required');
  }
  return opts;
}

let currentStepTag = 'C01_INIT';

function setStep(tag) {
  currentStepTag = tag;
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
  throw new Error('No Chromium/Chrome executable found (set DEV25_CHROME_BIN or --chrome-bin)');
}

function readAdapterToken(secretFilePath) {
  const raw = fs.readFileSync(secretFilePath, 'utf8').trim();
  const parsed = JSON.parse(raw);
  assert(
    parsed && typeof parsed.token === 'string' && parsed.token.length >= 16,
    'adapter secret file must contain non-empty token',
  );
  return parsed.token;
}

function verifyPngBuffer(buf, label, minW = 320, minH = 320) {
  assert(Buffer.isBuffer(buf) && buf.length > 64, `${label}: PNG buffer too small`);
  assert(buf.subarray(0, 8).equals(PNG_MAGIC), `${label}: invalid PNG magic signature`);
  assert(buf.subarray(12, 16).toString('ascii') === 'IHDR', `${label}: missing IHDR chunk`);
  const width = buf.readUInt32BE(16);
  const height = buf.readUInt32BE(20);
  assert(
    width >= minW && height >= minH,
    `${label}: PNG dims ${width}x${height} smaller than minimum ${minW}x${minH}`,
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

async function callTestingEndpoint(baseUrl, endpointPath, adapterToken, payload, includeToken = true) {
  const headers = { 'Content-Type': 'application/json' };
  if (includeToken) {
    headers['X-Functional-Session-Token'] = adapterToken;
  }
  return httpJson(`${baseUrl}${endpointPath}`, {
    method: 'POST',
    headers,
    body: payload,
  });
}

/**
 * Minimal pure Node.js 22.14.0 CDP Client over native WebSocket.
 */
class CdpBrowser {
  constructor(proc, ws, userDataDir, browserVersion) {
    this.proc = proc;
    this.ws = ws;
    this.userDataDir = userDataDir;
    this.browserVersion = browserVersion;
    this.nextId = 1;
    this.pending = new Map();
    this.sessionListeners = new Map();
    this.globalListeners = new Map();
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
            entry.reject(
              new Error(`CDP error (${entry.method}): ${msg.error.code} ${msg.error.message}`),
            );
          } else {
            entry.resolve(msg.result ?? {});
          }
        }
        return;
      }
      if (typeof msg.method === 'string') {
        if (msg.sessionId) {
          const map = this.sessionListeners.get(msg.sessionId);
          if (map) {
            const set = map.get(msg.method);
            if (set) {
              for (const fn of [...set]) {
                try {
                  fn(msg.params ?? {});
                } catch {
                  // Listeners handle their own errors.
                }
              }
            }
          }
        }
        const gset = this.globalListeners.get(msg.method);
        if (gset) {
          for (const fn of [...gset]) {
            try {
              fn(msg.params ?? {}, msg.sessionId ?? null);
            } catch {
              // Ignore listener errors.
            }
          }
        }
      }
    });

    ws.addEventListener('close', () => {
      this.closed = true;
      for (const [, entry] of this.pending) {
        entry.reject(new Error(`CDP WebSocket closed while waiting for ${entry.method}`));
      }
      this.pending.clear();
    });
  }

  static async launch(chromeBin) {
    const userDataDir = fs.mkdtempSync(path.join(os.tmpdir(), 'dev25-chrome-profile-'));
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
      const timer = setTimeout(() => {
        reject(new Error('Timed out waiting for Chromium DevTools listening URL'));
      }, 25_000);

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
    const versionResp = await fetch(`http://${parsedWs.host}/json/version`);
    const versionJson = versionResp.ok ? await versionResp.json() : {};
    const browserVersion =
      typeof versionJson.Browser === 'string'
        ? versionJson.Browser.replace(/\s+/g, '_')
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
      return Promise.reject(new Error(`CDP already closed before ${method}`));
    }
    const id = this.nextId++;
    const payload = { id, method, params };
    if (sessionId) {
      payload.sessionId = sessionId;
    }
    return new Promise((resolve, reject) => {
      const timer = setTimeout(() => {
        this.pending.delete(id);
        reject(new Error(`CDP command timed out (${timeoutMs}ms): ${method}`));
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
    return () => {
      set.delete(handler);
    };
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
      // Best-effort temp profile cleanup.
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
          .slice(0, 160);
        this.consoleErrors.push(text);
      }
    });
    this.on('Runtime.exceptionThrown', (params) => {
      const desc =
        params.exceptionDetails?.exception?.description ||
        params.exceptionDetails?.text ||
        'uncaught exception';
      this.pageExceptions.push(String(desc).slice(0, 200));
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
        'JS evaluation error';
      throw new Error(`evalJs failed: ${msg}`);
    }
    return res.result ? res.result.value : undefined;
  }

  async navigate(urlPath) {
    const targetUrl = urlPath.startsWith('http') ? urlPath : `${this.baseUrl}${urlPath}`;
    await this.send('Page.navigate', { url: targetUrl });
    await this.waitForCondition(
      `document.readyState === 'complete' && Boolean(document.querySelector('#root')) && document.querySelector('#root').childElementCount > 0`,
      `page mount (${urlPath})`,
      18_000,
    );
    await sleep(100);
  }

  async reload() {
    await this.send('Page.reload', { ignoreCache: false });
    await this.waitForCondition(
      `document.readyState === 'complete' && Boolean(document.querySelector('#root')) && document.querySelector('#root').childElementCount > 0`,
      'page reload mount',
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
        // Page might be navigating; retry until deadline.
      }
      await sleep(80);
    }
    const diag = await this.evalJs(
      `({ path: location.pathname, testids: [...document.querySelectorAll('[data-testid]')].map(e => e.getAttribute('data-testid')).slice(0, 25) })`,
    ).catch(() => ({}));
    throw new Error(`Timed out waiting for ${label}; dom=${JSON.stringify(diag)}`);
  }

  async waitForSelector(selector, timeoutMs = 15_000) {
    const selJson = JSON.stringify(selector);
    await this.waitForCondition(`document.querySelector(${selJson}) !== null`, selector, timeoutMs);
  }

  async waitForGone(selector, timeoutMs = 15_000) {
    const selJson = JSON.stringify(selector);
    await this.waitForCondition(
      `document.querySelector(${selJson}) === null`,
      `gone:${selector}`,
      timeoutMs,
    );
  }

  async exists(selector) {
    return this.evalJs(`document.querySelector(${JSON.stringify(selector)}) !== null`);
  }

  async textOf(selector) {
    return this.evalJs(
      `(() => { const el = document.querySelector(${JSON.stringify(selector)}); return el ? (el.textContent || '').trim() : null; })()`,
    );
  }

  async attrOf(selector, attr) {
    return this.evalJs(
      `(() => { const el = document.querySelector(${JSON.stringify(selector)}); return el ? el.getAttribute(${JSON.stringify(attr)}) : null; })()`,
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

  async refreshAndWaitReady(refreshBtnSelector, timeoutMs = 15_000) {
    await this.clickWhenEnabled(refreshBtnSelector, timeoutMs);
    await sleep(80);
    await this.waitForGone('[data-testid="state-loading"]', timeoutMs);
    await this.waitForSelector('[data-testid="state-ready"]', timeoutMs);
    await this.waitForCondition(
      `(() => { const el = document.querySelector(${JSON.stringify(refreshBtnSelector)}); return Boolean(el && !el.disabled); })()`,
      `ready-after-refresh:${refreshBtnSelector}`,
      timeoutMs,
    );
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

  async loginPersona(persona, expectedHomeTestId) {
    await this.navigate('/app/entry');
    await this.waitForSelector('[data-testid="entry-card"]');
    await this.waitForSelector('[data-testid="persona-select"]');
    await this.selectOption('[data-testid="persona-select"]', persona);
    await this.click('[data-testid="entry-submit-btn"]');
    await this.waitForSelector(`[data-testid="${expectedHomeTestId}"]`, 18_000);
    await this.waitForGone('[data-testid="state-loading"]', 18_000);
    await sleep(120);
  }

  async assertCleanRuntime(label) {
    assert(
      this.pageExceptions.length === 0,
      `${label}: uncaught page exceptions: ${this.pageExceptions.join('; ')}`,
    );
    assert(
      this.consoleErrors.length === 0,
      `${label}: console errors: ${this.consoleErrors.join('; ')}`,
    );
    assert(
      this.failedAssets.length === 0,
      `${label}: failed static assets: ${this.failedAssets.join('; ')}`,
    );
    assert(
      this.externalOrigins.length === 0,
      `${label}: forbidden external network calls: ${this.externalOrigins.join('; ')}`,
    );
  }

  async assertNoWebStorageSecrets(label) {
    const leaks = await this.evalJs(`(() => {
      const bad = [];
      const pats = [/genezis_session/i, /genezis_csrf/i, /session_mac/i, /bot_token/i, /bearer\\s+/i, /\\bv1\\.[A-Za-z0-9_-]{8,}\\./];
      for (const [name, store] of [['localStorage', window.localStorage], ['sessionStorage', window.sessionStorage]]) {
        for (let i = 0; i < store.length; i += 1) {
          const k = store.key(i) || '';
          const v = store.getItem(k) || '';
          for (const p of pats) {
            if (p.test(k) || p.test(v)) {
              bad.push(name + ':' + k);
              break;
            }
          }
        }
      }
      return bad;
    })()`);
    assert(Array.isArray(leaks) && leaks.length === 0, `${label}: web storage leak keys=${JSON.stringify(leaks)}`);
  }

  async assertNoHorizontalOverflow(label) {
    const metrics = await this.evalJs(
      `({ scrollW: document.documentElement.scrollWidth, innerW: window.innerWidth })`,
    );
    assert(
      metrics.scrollW <= metrics.innerW + 1,
      `${label}: horizontal overflow scrollWidth=${metrics.scrollW} > innerWidth=${metrics.innerW}`,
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
        if (lbl) {
          hitH = Math.max(hitH, lbl.getBoundingClientRect().height);
        }
        if (hitH < 43.5) {
          bad.push((el.getAttribute('data-testid') || el.tagName) + ':' + Math.round(hitH) + 'px');
        }
      }
      return bad;
    })()`);
    assert(
      Array.isArray(violations) && violations.length === 0,
      `${label}: touch targets < 44px: ${JSON.stringify(violations)}`,
    );
  }

  async assertNoRawI18nKeys(label) {
    const rawKeys = await this.evalJs(`(() => {
      const txt = document.body.innerText || '';
      const matches = txt.match(/\\b(?:app|entry|home|settings|reentry|states|roles|unavailable|dialog)\\.[a-zA-Z0-9_.]+\\b/g) || [];
      return matches.slice(0, 10);
    })()`);
    assert(
      Array.isArray(rawKeys) && rawKeys.length === 0,
      `${label}: raw i18n keys rendered: ${JSON.stringify(rawKeys)}`,
    );
  }

  async captureScreenshot(filename, minW = 320, minH = 320) {
    await this.evalJs(
      `new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(() => setTimeout(r, 120))))`,
    );
    const { data } = await this.send('Page.captureScreenshot', {
      format: 'png',
      fromSurface: true,
    });
    const buf = Buffer.from(data, 'base64');
    const info = verifyPngBuffer(buf, filename, minW, minH);
    fs.mkdirSync(this.screenshotDir, { recursive: true });
    fs.writeFileSync(path.join(this.screenshotDir, filename), buf);
    console.log(
      `DEV25_SCREENSHOT ${filename} bytes=${info.bytes} dims=${info.width}x${info.height} sha256=${info.sha256}`,
    );
    return info;
  }

  async getCookies() {
    const res = await this.send('Network.getCookies', { urls: [this.baseUrl] });
    return res.cookies || [];
  }

  async browserContractCall(childId, body, { includeCsrf = true, overrideCsrf = null } = {}) {
    return this.evalJs(`(async () => {
      const readCookie = (name) => {
        for (const p of (document.cookie || '').split(';')) {
          const i = p.indexOf('=');
          if (i > 0 && p.slice(0, i).trim() === name) return decodeURIComponent(p.slice(i + 1).trim());
        }
        return null;
      };
      const headers = { 'Content-Type': 'application/json', 'X-Contract-Manifest': '2' };
      const override = ${JSON.stringify(overrideCsrf)};
      if (override !== null) {
        headers['X-CSRF-Token'] = override;
      } else if (${includeCsrf ? 'true' : 'false'}) {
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

  async close() {
    for (const off of this.unsubs) {
      off();
    }
    this.unsubs = [];
    await this.browser.send('Target.closeTarget', { targetId: this.targetId }).catch(() => {});
    await this.browser
      .send('Target.disposeBrowserContext', { browserContextId: this.browserContextId })
      .catch(() => {});
  }
}

async function runPhase1(browser, opts, adapterToken) {
  console.log(`DEV25_BROWSER_VERSIONS node=${process.version} chrome=${browser.browserVersion}`);

  // =========================================================================
  // CRITERION 01: Signed Web Bundle, Strict CSP, Caching, SPA & Traversal
  // =========================================================================
  {
    setStep('C01_CSP');
    const htmlRes = await httpJson(`${opts.baseUrl}/app/`, { method: 'GET' });
    assert(htmlRes.status === 200, `C01_HTML GET /app/ expected 200, got ${htmlRes.status}`);
    const ct = (htmlRes.headers.get('content-type') || '').toLowerCase();
    assert(ct.includes('text/html'), `C01_HTML /app/ content-type expected text/html, got ${ct}`);
    const cc = (htmlRes.headers.get('cache-control') || '').toLowerCase();
    assert(cc.includes('no-store'), `C01_CACHE /app/ cache-control expected no-store, got ${cc}`);
    const nosniff = (htmlRes.headers.get('x-content-type-options') || '').toLowerCase();
    assert(nosniff === 'nosniff', `C01_NOSNIFF missing X-Content-Type-Options: nosniff`);
    const csp = htmlRes.headers.get('content-security-policy') || '';
    for (const directive of [
      "default-src 'self'",
      "script-src 'self'",
      "object-src 'none'",
      "base-uri 'none'",
      "frame-ancestors 'self' https://web.telegram.org",
    ]) {
      assert(csp.includes(directive), `C01_CSP missing directive: ${directive}`);
    }
    assert(!csp.includes('unsafe-eval'), 'C01_CSP must not allow unsafe-eval');

    setStep('C01_ASSETS');
    const vendorRes = await httpJson(`${opts.baseUrl}/app/vendor/telegram-web-app.js`, { method: 'GET' });
    assert(vendorRes.status === 200, `C01_VENDOR telegram-web-app.js expected 200, got ${vendorRes.status}`);
    assert(
      (vendorRes.headers.get('cache-control') || '').toLowerCase().includes('immutable'),
      'C01_VENDOR script must be immutable cached',
    );

    const jsMatch = htmlRes.text.match(/\/app\/assets\/[^"'\s]+\.js/);
    const cssMatch = htmlRes.text.match(/\/app\/assets\/[^"'\s]+\.css/);
    assert(jsMatch && cssMatch, 'C01_ASSETS index.html must reference hashed JS and CSS under /app/assets/');
    for (const assetPath of [jsMatch[0], cssMatch[0]]) {
      const aRes = await httpJson(`${opts.baseUrl}${assetPath}`, { method: 'GET' });
      assert(aRes.status === 200, `C01_ASSETS ${assetPath} expected 200, got ${aRes.status}`);
      assert(
        (aRes.headers.get('cache-control') || '').toLowerCase().includes('immutable'),
        `C01_ASSETS ${assetPath} must have immutable cache-control`,
      );
    }

    setStep('C01_TRAVERSAL');
    const travRes = await httpJson(`${opts.baseUrl}/app/..%2Frelease.json`, { method: 'GET' });
    assert(travRes.status === 400, `C01_TRAVERSAL expected 400, got ${travRes.status}`);

    const missAssetRes = await httpJson(`${opts.baseUrl}/app/assets/missing-dev25.js`, { method: 'GET' });
    assert(missAssetRes.status === 404, `C01_MISSING_ASSET expected 404, got ${missAssetRes.status}`);

    setStep('C01_BRIDGE');
    const page = await browser.newIsolatedPage(opts.baseUrl, opts.screenshotDir);
    try {
      await page.navigate('/app/nonexistent-dev25-route');
      await page.waitForSelector('[data-testid="unknown-route-view"]');
      await page.waitForSelector('[data-testid="unknown-route-home-btn"]');
      const hasTgBridge = await page.evalJs(`Boolean(window.Telegram && window.Telegram.WebApp)`);
      assert(hasTgBridge, 'C01_BRIDGE local vendored window.Telegram.WebApp must be initialized');
      await page.assertCleanRuntime('C01_RUNTIME');
      await page.assertNoWebStorageSecrets('C01_STORAGE');
    } finally {
      await page.close();
    }
    console.log('DEV25_CRITERION_01=PASS');
  }

  // =========================================================================
  // CRITERION 02: Cookies, CSRF/Origin Enforcement, Reentry Handoff & Revoke
  // =========================================================================
  {
    setStep('C02_COOKIE');
    const page = await browser.newIsolatedPage(opts.baseUrl, opts.screenshotDir);
    try {
      await page.loginPersona('owner', 'home-owner');
      await page.assertNoWebStorageSecrets('C02_STORAGE');

      const docCookie = await page.evalJs('document.cookie');
      assert(!docCookie.includes('genezis_session'), 'C02_COOKIE genezis_session MUST be HttpOnly (unreadable in JS)');
      assert(docCookie.includes('genezis_csrf='), 'C02_COOKIE genezis_csrf must be readable by JS for double-submit');

      const cdpCookies = await page.getCookies();
      const sessCookie = cdpCookies.find((c) => c.name === 'genezis_session');
      const csrfCookie = cdpCookies.find((c) => c.name === 'genezis_csrf');
      assert(sessCookie && sessCookie.httpOnly === true, 'C02_COOKIE genezis_session must have httpOnly=true');
      assert(sessCookie.sameSite === 'Strict', `C02_COOKIE genezis_session sameSite expected Strict, got ${sessCookie.sameSite}`);
      assert(csrfCookie && csrfCookie.sameSite === 'Strict', 'C02_COOKIE genezis_csrf must have sameSite=Strict');

      const readRes = await page.browserContractCall(
        'CR-02.session.read.v1',
        { request_id: randId('req'), scope: { kind: 'GLOBAL_OWNER' }, input: {} },
        { includeCsrf: false },
      );
      assert(readRes.status === 200 && readRes.json?.result?.subject_id, 'C02_SESSION_READ expected 200');
      const sessionId = sessCookie.value.split('.')[1];
      assert(sessionId && sessionId.startsWith('sess-'), 'C02_COOKIE session_id must parse from HttpOnly session cookie');

      setStep('C02_CSRF');
      // Missing CSRF header -> 403 FORBIDDEN
      const noCsrf = await page.browserContractCall(
        'CR-02.session.refresh.v1',
        {
          request_id: randId('req'),
          scope: { kind: 'GLOBAL_OWNER' },
          input: { session_id: sessionId },
          idempotency_key: randId('idem'),
          expected_version: 1,
        },
        { includeCsrf: false },
      );
      assert(noCsrf.status === 403 && noCsrf.json?.code === 'FORBIDDEN', `C02_CSRF missing CSRF expected 403, got ${noCsrf.status}`);

      // Wrong CSRF header -> 403 FORBIDDEN
      const badCsrf = await page.browserContractCall(
        'CR-02.session.refresh.v1',
        {
          request_id: randId('req'),
          scope: { kind: 'GLOBAL_OWNER' },
          input: { session_id: sessionId },
          idempotency_key: randId('idem'),
          expected_version: 1,
        },
        { overrideCsrf: 'bogus-csrf-token-value' },
      );
      assert(badCsrf.status === 403 && badCsrf.json?.code === 'FORBIDDEN', `C02_CSRF bad CSRF expected 403, got ${badCsrf.status}`);

      setStep('C02_ORIGIN');
      // Bad Origin header with valid cookies + CSRF -> 403 FORBIDDEN
      const cookieHeader = `genezis_session=${sessCookie.value}; genezis_csrf=${csrfCookie.value}`;
      const badOrigin = await httpJson(`${opts.baseUrl}/v2/contracts/CR-02.session.refresh.v1`, {
        method: 'POST',
        headers: {
          'Content-Type': 'application/json',
          'X-Contract-Manifest': '2',
          Cookie: cookieHeader,
          'X-CSRF-Token': csrfCookie.value,
          Origin: 'https://evil.example.invalid',
        },
        body: {
          request_id: randId('req'),
          scope: { kind: 'GLOBAL_OWNER' },
          input: { session_id: sessionId },
          idempotency_key: randId('idem'),
          expected_version: 1,
        },
      });
      assert(badOrigin.status === 403 && badOrigin.json?.code === 'FORBIDDEN', `C02_ORIGIN bad Origin expected 403, got ${badOrigin.status}`);

      // Valid CSRF + same-origin refresh -> 200
      const goodRefresh = await page.browserContractCall(
        'CR-02.session.refresh.v1',
        {
          request_id: randId('req'),
          scope: { kind: 'GLOBAL_OWNER' },
          input: { session_id: sessionId },
          idempotency_key: randId('idem'),
          expected_version: 1,
        },
        { includeCsrf: true },
      );
      assert(goodRefresh.status === 200, `C02_REFRESH valid refresh expected 200, got ${goodRefresh.status}`);

      setStep('C02_REENTRY');
      // External Browser Reentry UI flow + replay rejection
      await page.click('[data-testid="owner-reentry-btn"]');
      await page.waitForSelector('[data-testid="reentry-start-btn"]');
      await page.click('[data-testid="reentry-start-btn"]');
      await page.waitForCondition(
        `(() => { const b = document.querySelector('[data-testid="reentry-complete-btn"]'); return Boolean(b && !b.disabled); })()`,
        'reentry complete button enabled',
      );
      await page.click('[data-testid="reentry-complete-btn"]');
      await page.waitForCondition(
        `(() => { return (document.body.innerText || '').includes('CONSUMED') && !document.querySelector('[data-testid="state-error"]'); })()`,
        'reentry completed CONSUMED receipt',
      );
      // Verify single-use handoff replay rejection directly via contract
      const start2 = await page.browserContractCall('CR-14.assurance.browser.start.v1', {
        request_id: randId('req'),
        scope: { kind: 'GLOBAL_OWNER' },
        input: { intent_id: randId('intent'), challenge_id: randId('chal') },
        idempotency_key: randId('idem'),
        expected_version: 1,
      });
      assert(
        start2.status === 200 && start2.json?.result?.authorization_url,
        `C02_REENTRY start expected 200, got ${start2.status}`,
      );
      const authUrl = new URL(start2.json.result.authorization_url, opts.baseUrl);
      const hid = authUrl.searchParams.get('handoff_id') || start2.json.result.reference_id;
      const stateNonce = authUrl.searchParams.get('state_nonce') || '';
      const browserReceiptId = authUrl.searchParams.get('browser_receipt_id') || '';
      const handoffVer = Number(start2.json.result.version || 1);
      assert(hid && stateNonce && browserReceiptId, 'C02_REENTRY start must return handoff_id, state_nonce, browser_receipt_id');

      const comp1 = await page.browserContractCall('CR-14.assurance.browser.complete.v1', {
        request_id: randId('req'),
        scope: { kind: 'GLOBAL_OWNER' },
        input: { handoff_id: hid, browser_receipt_id: browserReceiptId, state_nonce: stateNonce },
        idempotency_key: randId('idem'),
        expected_version: handoffVer,
      });
      assert(comp1.status === 200, `C02_REENTRY complete 1 expected 200, got ${comp1.status}`);
      const compReplay = await page.browserContractCall('CR-14.assurance.browser.complete.v1', {
        request_id: randId('req'),
        scope: { kind: 'GLOBAL_OWNER' },
        input: { handoff_id: hid, browser_receipt_id: browserReceiptId, state_nonce: stateNonce },
        idempotency_key: randId('idem'),
        expected_version: handoffVer,
      });
      assert(
        compReplay.status === 409,
        `C02_REENTRY replay expected 409, got ${compReplay.status}`,
      );

      setStep('C02_REVOKE');
      // Logout / session revoke -> clears cookies & subsequent read returns 401
      await page.click('[data-testid="logout-btn"]');
      await page.waitForSelector('[data-testid="entry-card"]');
      const afterRevoke = await page.browserContractCall(
        'CR-02.session.read.v1',
        { request_id: randId('req'), scope: { kind: 'GLOBAL_OWNER' }, input: {} },
        { includeCsrf: false },
      );
      assert(afterRevoke.status === 401, `C02_REVOKE post-revoke session.read expected 401, got ${afterRevoke.status}`);
      await page.assertCleanRuntime('C02_RUNTIME');
    } finally {
      await page.close();
    }
    console.log('DEV25_CRITERION_02=PASS');
  }

  // =========================================================================
  // CRITERION 03: Role-Free Authority, Live Grant/Revoke, Diagnostics Gate, Cross-Tenant
  // =========================================================================
  {
    setStep('C03_DIAG');
    // 3a. Owner without diagnostics.read -> diagnostics denied + cross-tenant proj-beta denied
    const ownerPage = await browser.newIsolatedPage(opts.baseUrl, opts.screenshotDir);
    try {
      await ownerPage.loginPersona('owner', 'home-owner');
      assert(await ownerPage.exists('[data-testid="diagnostics-denied-notice"]'), 'C03_DIAG standard owner must see diagnostics denied notice');
      assert(!(await ownerPage.exists('[data-testid="diagnostics-load-btn"]')), 'C03_DIAG standard owner must NOT have diagnostics load btn');

      const diagDenied = await ownerPage.browserContractCall(
        'CR-10.diagnostics.read.v1',
        { request_id: randId('req'), scope: { kind: 'TENANT', tenant_id: 'proj-alpha' }, input: {} },
        { includeCsrf: false },
      );
      assert(diagDenied.status === 403, `C03_DIAG owner diagnostics.read expected 403, got ${diagDenied.status}`);

      setStep('C03_TENANT');
      const crossTenant = await ownerPage.browserContractCall(
        'CR-01.project.read.v1',
        { request_id: randId('req'), scope: { kind: 'TENANT', tenant_id: 'proj-beta' }, input: {} },
        { includeCsrf: false },
      );
      assert(
        crossTenant.status === 403 || crossTenant.status === 404,
        `C03_TENANT cross-tenant proj-beta expected 403/404, got ${crossTenant.status}`,
      );

      // Privileged testing endpoint MUST reject browser-only request without adapter token
      const noTokMut = await callTestingEndpoint(
        opts.baseUrl,
        '/v2/testing/mutate-capability',
        adapterToken,
        { operation: 'grant', persona: 'owner', tenant_id: 'proj-alpha', action: 'diagnostics.read' },
        false,
      );
      assert(noTokMut.status === 401, `C03_ADAPTER mutate-capability without token expected 401, got ${noTokMut.status}`);
      await ownerPage.assertCleanRuntime('C03_OWNER_RUNTIME');
    } finally {
      await ownerPage.close();
    }

    setStep('C03_OWNER_DIAG');
    // 3b. owner_with_diag -> diagnostics explicitly granted & loads 200
    const diagPage = await browser.newIsolatedPage(opts.baseUrl, opts.screenshotDir);
    try {
      await diagPage.loginPersona('owner_with_diag', 'home-owner');
      await diagPage.waitForSelector('[data-testid="diagnostics-load-btn"]');
      await diagPage.click('[data-testid="diagnostics-load-btn"]');
      await diagPage.waitForSelector('[data-testid="diagnostics-entries"]');
      await diagPage.assertCleanRuntime('C03_OWNER_DIAG');
    } finally {
      await diagPage.close();
    }

    setStep('C03_ADMIN_LOGIN');
    // 3c. Admin live revoke (`form.publish`) & live delegated grant (`diagnostics.read`)
    const adminPage = await browser.newIsolatedPage(opts.baseUrl, opts.screenshotDir);
    try {
      await adminPage.loginPersona('admin', 'home-admin');
      await adminPage.waitForSelector('[data-testid="state-ready"]');

      setStep('C03_ADMIN_CARD');
      await adminPage.waitForSelector('[data-testid="action-card-CR-09.rule.publish.v1"]');

      // Preflight while permitted -> honest 409 INVALID_STATE (never fake 200)
      const preBefore = await adminPage.browserContractCall('CR-09.rule.publish.v1', {
        request_id: randId('req'),
        scope: { kind: 'TENANT', tenant_id: 'proj-alpha' },
        input: {},
      });
      assert(preBefore.status === 409, `C03_PREFLIGHT permitted guarded preflight expected 409, got ${preBefore.status}`);

      setStep('C03_ADMIN_REVOKE_WAIT');
      // Revoke form.publish live
      const revRes = await callTestingEndpoint(
        opts.baseUrl,
        '/v2/testing/mutate-capability',
        adapterToken,
        { operation: 'revoke', persona: 'admin', tenant_id: 'proj-alpha', action: 'form.publish' },
      );
      assert(revRes.status === 200, `C03_REVOKE form.publish expected 200, got ${revRes.status}`);

      await adminPage.refreshAndWaitReady('[data-testid="admin-refresh-btn"]');
      await adminPage.waitForGone('[data-testid="action-card-CR-09.rule.publish.v1"]');

      const preAfter = await adminPage.browserContractCall('CR-09.rule.publish.v1', {
        request_id: randId('req'),
        scope: { kind: 'TENANT', tenant_id: 'proj-alpha' },
        input: {},
      });
      assert(preAfter.status === 403, `C03_REVOKE revoked rule.publish expected 403, got ${preAfter.status}`);

      setStep('C03_ADMIN_GRANT_WAIT');
      // Real delegation attenuation invariant (`authority::policy::current_grant` requires
      // `child.actions.is_subset(&parent.actions)`): grant `diagnostics.read` to root parent
      // `owner` first, then delegate to `admin`, and restore both cleanly afterward.
      const grantOwnerDiag = await callTestingEndpoint(
        opts.baseUrl,
        '/v2/testing/mutate-capability',
        adapterToken,
        { operation: 'grant', persona: 'owner', tenant_id: 'proj-alpha', action: 'diagnostics.read' },
      );
      assert(grantOwnerDiag.status === 200, `C03_GRANT parent owner diagnostics.read expected 200, got ${grantOwnerDiag.status}`);

      const grantDiag = await callTestingEndpoint(
        opts.baseUrl,
        '/v2/testing/mutate-capability',
        adapterToken,
        { operation: 'grant', persona: 'admin', tenant_id: 'proj-alpha', action: 'diagnostics.read' },
      );
      assert(grantDiag.status === 200, `C03_GRANT admin diagnostics.read expected 200, got ${grantDiag.status}`);

      await adminPage.refreshAndWaitReady('[data-testid="admin-refresh-btn"]');
      await adminPage.waitForSelector('[data-testid="diagnostics-load-btn"]');

      setStep('C03_ADMIN_DIAG_LOAD');
      await adminPage.clickWhenEnabled('[data-testid="diagnostics-load-btn"]');
      await adminPage.waitForSelector('[data-testid="diagnostics-entries"]');

      setStep('C03_ADMIN_RESTORE');
      // Restore baseline grants in valid subset order: revoke child admin first, then root owner
      const restoreAdminDiag = await callTestingEndpoint(
        opts.baseUrl,
        '/v2/testing/mutate-capability',
        adapterToken,
        { operation: 'revoke', persona: 'admin', tenant_id: 'proj-alpha', action: 'diagnostics.read' },
      );
      assert(restoreAdminDiag.status === 200, 'C03_RESTORE revoke admin diagnostics.read failed');
      const restoreOwnerDiag = await callTestingEndpoint(
        opts.baseUrl,
        '/v2/testing/mutate-capability',
        adapterToken,
        { operation: 'revoke', persona: 'owner', tenant_id: 'proj-alpha', action: 'diagnostics.read' },
      );
      assert(restoreOwnerDiag.status === 200, 'C03_RESTORE revoke owner diagnostics.read failed');
      const restoreForm = await callTestingEndpoint(
        opts.baseUrl,
        '/v2/testing/mutate-capability',
        adapterToken,
        { operation: 'grant', persona: 'admin', tenant_id: 'proj-alpha', action: 'form.publish' },
      );
      assert(restoreForm.status === 200, 'C03_RESTORE grant admin form.publish failed');
      await adminPage.assertCleanRuntime('C03_ADMIN_RUNTIME');
    } finally {
      await adminPage.close();
    }
    console.log('DEV25_CRITERION_03=PASS');
  }

  // =========================================================================
  // CRITERION 04: All 5 Role Homes + Public Visitor + Screenshots 01..05
  // =========================================================================
  {
    setStep('C04_OWNER');
    // 01 Owner (390x844) + project context switching (proj-alpha <-> proj-gamma)
    const p1 = await browser.newIsolatedPage(opts.baseUrl, opts.screenshotDir, { width: 390, height: 844 });
    try {
      await p1.loginPersona('owner', 'home-owner');
      await p1.waitForSelector('[data-testid="context-selector"]');
      const initialProj = await p1.textOf('[data-testid="owner-project-id"]');
      assert(initialProj === 'proj-alpha', `C04_OWNER initial project expected proj-alpha, got ${initialProj}`);
      await p1.selectOption('[data-testid="context-selector"]', 'proj-gamma');
      await p1.waitForCondition(
        `document.querySelector('[data-testid="owner-project-id"]')?.textContent?.trim() === 'proj-gamma'`,
        'switch to proj-gamma',
      );
      await p1.selectOption('[data-testid="context-selector"]', 'proj-alpha');
      await p1.waitForCondition(
        `document.querySelector('[data-testid="owner-project-id"]')?.textContent?.trim() === 'proj-alpha'`,
        'switch back to proj-alpha',
      );
      await p1.assertNoHorizontalOverflow('C04_OWNER');
      await p1.captureScreenshot('01_owner_mobile.png', 320, 320);
      await p1.assertCleanRuntime('C04_OWNER');
    } finally {
      await p1.close();
    }

    setStep('C04_ADMIN');
    // 02 Admin (390x844)
    const p2 = await browser.newIsolatedPage(opts.baseUrl, opts.screenshotDir, { width: 390, height: 844 });
    try {
      await p2.loginPersona('admin', 'home-admin');
      await p2.waitForSelector('[data-testid="admin-review-paths"]');
      await p2.assertNoHorizontalOverflow('C04_ADMIN');
      await p2.captureScreenshot('02_admin_mobile.png', 320, 320);
      await p2.assertCleanRuntime('C04_ADMIN');
    } finally {
      await p2.close();
    }

    setStep('C04_MODERATOR');
    // 03 Moderator (390x844) — verify NO owner-only custody/binding controls
    const p3 = await browser.newIsolatedPage(opts.baseUrl, opts.screenshotDir, { width: 390, height: 844 });
    try {
      await p3.loginPersona('moderator', 'home-moderator');
      await p3.waitForSelector('[data-testid="moderator-scope-card"]');
      assert(
        !(await p3.exists('[data-testid="action-card-CR-01.binding.rotate.v1"]')),
        'C04_MODERATOR must NOT have binding.rotate custody action',
      );
      await p3.assertNoHorizontalOverflow('C04_MODERATOR');
      await p3.captureScreenshot('03_moderator_mobile.png', 320, 320);
      await p3.assertCleanRuntime('C04_MODERATOR');
    } finally {
      await p3.close();
    }

    setStep('C04_MEMBER');
    // 04 Member (390x844)
    const p4 = await browser.newIsolatedPage(opts.baseUrl, opts.screenshotDir, { width: 390, height: 844 });
    try {
      await p4.loginPersona('member', 'home-member');
      await p4.waitForSelector('[data-testid="community-status-card"]');
      await p4.assertNoHorizontalOverflow('C04_MEMBER');
      await p4.captureScreenshot('04_member_mobile.png', 320, 320);
      await p4.assertCleanRuntime('C04_MEMBER');
    } finally {
      await p4.close();
    }

    setStep('C04_VISITOR');
    // 05 Public Visitor + Applicant (390x844)
    const p5 = await browser.newIsolatedPage(opts.baseUrl, opts.screenshotDir, { width: 390, height: 844 });
    try {
      await p5.navigate('/app/entry');
      await p5.waitForSelector('[data-testid="visitor-continue-btn"]');
      await p5.click('[data-testid="visitor-continue-btn"]');
      await p5.waitForSelector('[data-testid="home-applicant"]');
      await p5.waitForGone('[data-testid="state-loading"]');
      await p5.waitForSelector('[data-testid="public-visitor-notice"]');
      await p5.waitForSelector('[data-testid="permitted-actions-empty"]');
      const visCount = await p5.textOf('[data-testid="permitted-actions-count"]');
      assert(visCount && visCount.includes('0'), `C04_VISITOR actions count expected 0, got ${visCount}`);
      await p5.assertNoHorizontalOverflow('C04_VISITOR');
      await p5.captureScreenshot('05_applicant_visitor_mobile.png', 320, 320);

      setStep('C04_APPLICANT');
      // Authenticated Applicant also sees zero privileged actions
      await p5.loginPersona('applicant', 'home-applicant');
      await p5.waitForSelector('[data-testid="permitted-actions-empty"]');
      await p5.assertCleanRuntime('C04_APPLICANT');
    } finally {
      await p5.close();
    }
    console.log('DEV25_CRITERION_04=PASS');
  }

  // =========================================================================
  // CRITERION 05: Truthful Separation of Publication, Onboarding, Grant, Observation & UTC
  // =========================================================================
  {
    setStep('C05_TRUTH');
    const page = await browser.newIsolatedPage(opts.baseUrl, opts.screenshotDir, { width: 390, height: 844 });
    try {
      // Seed SUBMITTED + GRANTED + UNKNOWN + clear_observed_at
      const seed1 = await callTestingEndpoint(opts.baseUrl, '/v2/testing/seed-home', adapterToken, {
        community_id: 'comm-alpha',
        tenant_id: 'proj-alpha',
        publication_state: 'PUBLISHED',
        persona: 'member',
        onboarding_state: 'SUBMITTED',
        submission_id: 'sub-dev25-truth-1',
        grant_state: 'GRANTED',
        grant_version: 2,
        observation: 'UNKNOWN',
        clear_observed_at: true,
      });
      assert(seed1.status === 200, `C05_TRUTH seed1 expected 200, got ${seed1.status}`);

      await page.loginPersona('member', 'home-member');
      await page.waitForSelector('[data-testid="publication-state-badge"]');
      await page.waitForSelector('[data-testid="onboarding-state-badge"]');
      await page.waitForSelector('[data-testid="grant-state-badge"]');
      await page.waitForSelector('[data-testid="observation-state-badge"]');
      await page.waitForSelector('[data-testid="observation-unknown-notice"]');
      const obsAtUnknown = await page.textOf('[data-testid="observed-at-text"]');
      assert(obsAtUnknown && !obsAtUnknown.includes('2026-'), `C05_TRUTH null observed_at must not fabricate timestamp: ${obsAtUnknown}`);

      // Seed PRESENT + explicit UTC observed_at
      setStep('C05_UTC');
      const seed2 = await callTestingEndpoint(opts.baseUrl, '/v2/testing/seed-home', adapterToken, {
        community_id: 'comm-alpha',
        tenant_id: 'proj-alpha',
        persona: 'member',
        observation: 'PRESENT',
        observed_at: '2026-12-06T12:34:56Z',
      });
      assert(seed2.status === 200, `C05_UTC seed2 expected 200, got ${seed2.status}`);
      await page.refreshAndWaitReady('[data-testid="member-refresh-btn"]');
      await page.waitForGone('[data-testid="observation-unknown-notice"]');
      const obsAtPresent = await page.textOf('[data-testid="observed-at-text"]');
      assert(
        obsAtPresent && obsAtPresent.includes('UTC') && obsAtPresent.includes('2026'),
        `C05_UTC observed_at must display explicit UTC timestamp, got: ${obsAtPresent}`,
      );

      setStep('C05_UNCONFIGURED');
      // Seed UNCONFIGURED publication state -> unconfigured notice & no rules box
      const seed3 = await callTestingEndpoint(opts.baseUrl, '/v2/testing/seed-home', adapterToken, {
        community_id: 'comm-alpha',
        tenant_id: 'proj-alpha',
        publication_state: 'UNCONFIGURED',
        clear_rules: true,
      });
      assert(seed3.status === 200, `C05_UNCONFIGURED seed3 expected 200, got ${seed3.status}`);
      await page.refreshAndWaitReady('[data-testid="member-refresh-btn"]');
      await page.waitForSelector('[data-testid="unconfigured-rules-notice"]');
      assert(!(await page.exists('[data-testid="community-rules-box"]')), 'C05_UNCONFIGURED must hide rules box');

      // Restore comm-alpha to PUBLISHED for remaining criteria
      const restore = await callTestingEndpoint(opts.baseUrl, '/v2/testing/seed-home', adapterToken, {
        community_id: 'comm-alpha',
        tenant_id: 'proj-alpha',
        publication_state: 'PUBLISHED',
        rules: {
          form_id: 'form-alpha-v1',
          rules_version: 1,
          locale: 'ru',
          rules_text: 'Правила сообщества Alpha (DEV-25).',
          locale_fallback: false,
        },
        persona: 'member',
        onboarding_state: 'SUBMITTED',
        grant_state: 'GRANTED',
        observation: 'PRESENT',
        observed_at: '2026-12-06T12:00:00Z',
      });
      assert(restore.status === 200, `C05_RESTORE expected 200, got ${restore.status}`);
      await page.assertCleanRuntime('C05_RUNTIME');
    } finally {
      await page.close();
    }
    console.log('DEV25_CRITERION_05=PASS');
  }

  // =========================================================================
  // CRITERION 06 + C07 Part 1 + CRITERION 08: RU/EN Toggle, Persist Before Restart,
  // Responsive 320px/1280px, Keyboard/SafeDialog Focus Restore, PNGs 06, 07, 08
  // =========================================================================
  let persistedState = null;
  {
    setStep('C06_RU');
    const page = await browser.newIsolatedPage(opts.baseUrl, opts.screenshotDir, { width: 390, height: 844 });
    try {
      await page.loginPersona('owner', 'home-owner');

      // Verify RU default localization + zero raw i18n keys
      const langRu = await page.evalJs('document.documentElement.lang');
      assert(langRu === 'ru', `C06_RU default locale expected ru, got ${langRu}`);
      const ruBody = await page.evalJs('document.body.innerText');
      assert(/[А-Яа-яЁё]/.test(ruBody), 'C06_RU mode must render Russian Cyrillic UI text');
      await page.assertNoRawI18nKeys('C06_RU');

      setStep('C06_EN');
      // Switch to EN via Settings and persist to PostgreSQL
      await page.click('[data-testid="owner-settings-btn"]');
      await page.waitForSelector('[data-testid="settings-view"]');
      await page.waitForCondition(
        `(() => { const b = document.querySelector('[data-testid="preferences-save-btn"]'); return Boolean(b && !b.disabled); })()`,
        'settings ready before save',
      );
      await page.click('[data-testid="locale-en-btn"]');
      await page.click('[data-testid="preferences-save-btn"]');
      await page.waitForCondition(
        `document.documentElement.lang === 'en'`,
        'document lang switched to en',
      );
      await page.assertNoRawI18nKeys('C06_EN_SETTINGS');

      setStep('C03_BACK_NAV');
      // Probe A: Verify actual browser Back navigation (`nav-back` -> `window.history.back()`)
      // as well as `nav-settings` and `nav-home` shell navigation.
      const settingsPath = await page.evalJs('window.location.pathname');
      assert(settingsPath === '/app/settings', `C03_BACK_NAV expected /app/settings, got ${settingsPath}`);
      await page.waitForSelector('[data-testid="nav-back"]');
      await page.clickWhenEnabled('[data-testid="nav-back"]');
      await page.waitForCondition(
        `window.location.pathname === '/app/owner' && document.querySelector('[data-testid="home-owner"]') !== null && document.querySelector('[data-testid="state-loading"]') === null`,
        'C03_BACK_NAV history.back() to /app/owner',
      );
      await page.clickWhenEnabled('[data-testid="nav-settings"]');
      await page.waitForSelector('[data-testid="settings-view"]');
      await page.clickWhenEnabled('[data-testid="nav-home"]');
      await page.waitForSelector('[data-testid="home-owner"]');
      await page.waitForGone('[data-testid="state-loading"]');

      setStep('C06_EN');
      await page.assertNoRawI18nKeys('C06_EN_HOME');
      const enHeading = await page.textOf('h1');
      assert(enHeading && !/[А-Яа-яЁё]/.test(enHeading), `C06_EN heading must not leak Russian: ${enHeading}`);
      await page.captureScreenshot('06_ru_en_comparison.png', 320, 320);

      // Save durable session cookies privately for Phase 2 (post-Core-restart C07 check)
      const cdpCookies = await page.getCookies();
      const sCookie = cdpCookies.find((c) => c.name === 'genezis_session');
      const cCookie = cdpCookies.find((c) => c.name === 'genezis_csrf');
      assert(sCookie && cCookie, 'C07_STATE owner session & csrf cookies must be present');
      persistedState = {
        sessionCookie: sCookie.value,
        csrfCookie: cCookie.value,
      };
      console.log('DEV25_CRITERION_06=PASS');

      setStep('C08_TOUCH');
      // C08: 320px narrow mobile layout + touch targets + 07_mobile_320px.png
      await page.setViewport(320, 640);
      await sleep(120);
      await page.assertNoHorizontalOverflow('C08_320PX');
      await page.assertTouchTargets('C08_TOUCH');
      await page.captureScreenshot('07_mobile_320px.png', 320, 320);

      setStep('C08_DIALOG');
      // C08: 1280x800 desktop responsive layout + SafeDialog Escape & focus restore + 08_desktop_responsive.png
      await page.setViewport(1280, 800);
      await sleep(120);
      await page.assertNoHorizontalOverflow('C08_1280PX');
      const hasLandmarks = await page.evalJs(
        `Boolean(document.querySelector('main#main-content') && document.querySelector('header[data-testid="app-header"]'))`,
      );
      assert(hasLandmarks, 'C08_LANDMARKS accessible main/header landmarks missing');

      // Open SafeDialog via guarded preflight trigger, verify focus trap & Escape restore
      const triggerSel = '[data-testid="action-trigger-CR-09.rule.publish.v1"]';
      await page.waitForSelector(triggerSel);
      await page.evalJs(`document.querySelector(${JSON.stringify(triggerSel)}).focus()`);
      await page.click(triggerSel);
      await page.waitForSelector('[data-testid="guarded-action-dialog"]');
      const dialogRole = await page.attrOf('[data-testid="guarded-action-dialog"]', 'role');
      const dialogModal = await page.attrOf('[data-testid="guarded-action-dialog"]', 'aria-modal');
      assert(dialogRole === 'dialog' && dialogModal === 'true', 'C08_DIALOG SafeDialog missing role=dialog/aria-modal=true');
      await page.waitForCondition(
        `document.querySelector('[data-testid="guarded-action-dialog"]')?.contains(document.activeElement)`,
        'focus inside SafeDialog',
      );
      await page.send('Input.dispatchKeyEvent', {
        type: 'keyDown',
        key: 'Escape',
        code: 'Escape',
        windowsVirtualKeyCode: 27,
        nativeVirtualKeyCode: 27,
      });
      await page.send('Input.dispatchKeyEvent', {
        type: 'keyUp',
        key: 'Escape',
        code: 'Escape',
        windowsVirtualKeyCode: 27,
        nativeVirtualKeyCode: 27,
      });
      await page.waitForGone('[data-testid="guarded-action-dialog"]');
      await page.waitForCondition(
        `document.activeElement?.getAttribute('data-testid') === 'action-trigger-CR-09.rule.publish.v1'`,
        'C08_DIALOG Escape focus restore to triggering button',
        5_000,
      );

      setStep('C08_KEYBOARD_TAB');
      // Probe C (Part 1): Real keyboard Tab traversal across interactive controls
      await page.waitForSelector('[data-testid="lang-quick-toggle"]');
      await page.evalJs(`document.querySelector('[data-testid="lang-quick-toggle"]').focus()`);
      const initialFocusId = await page.evalJs(
        `document.activeElement?.getAttribute('data-testid') || ''`,
      );
      assert(
        initialFocusId === 'lang-quick-toggle',
        `C08_KEYBOARD_TAB initial focus expected lang-quick-toggle, got ${initialFocusId}`,
      );
      const tabTargets = [];
      for (let stepIdx = 0; stepIdx < 4; stepIdx += 1) {
        await page.send('Input.dispatchKeyEvent', {
          type: 'keyDown',
          key: 'Tab',
          code: 'Tab',
          windowsVirtualKeyCode: 9,
          nativeVirtualKeyCode: 9,
        });
        await page.send('Input.dispatchKeyEvent', {
          type: 'keyUp',
          key: 'Tab',
          code: 'Tab',
          windowsVirtualKeyCode: 9,
          nativeVirtualKeyCode: 9,
        });
        await sleep(40);
        const info = await page.evalJs(`(() => {
          const el = document.activeElement;
          return {
            tag: el ? el.tagName : 'NONE',
            testid: el ? (el.getAttribute('data-testid') || '') : '',
            href: el ? (el.getAttribute('href') || '') : '',
            id: el ? (el.id || '') : '',
          };
        })()`);
        assert(
          info && info.tag !== 'BODY' && info.tag !== 'HTML' && info.tag !== 'NONE',
          `C08_KEYBOARD_TAB step ${stepIdx + 1} lost interactive focus: ${JSON.stringify(info)}`,
        );
        tabTargets.push(info);
      }
      assert(
        tabTargets.some((t) => t.testid !== 'lang-quick-toggle'),
        'C08_KEYBOARD_TAB focus did not move away from lang-quick-toggle',
      );
      const distinctFocused = new Set(
        tabTargets.map((t) => `${t.tag}|${t.testid}|${t.href}|${t.id}`),
      );
      assert(
        distinctFocused.size >= 3,
        `C08_KEYBOARD_TAB expected >= 3 distinct interactive elements, got ${distinctFocused.size}`,
      );

      setStep('C08_OS_REDUCED_MOTION');
      // Probe C (Part 2): OS prefers-reduced-motion media query emulation
      const baseMotion = await page.evalJs(`({
        attr: document.documentElement.dataset.reducedMotion || '',
        mq: window.matchMedia('(prefers-reduced-motion: reduce)').matches,
      })`);
      assert(
        baseMotion.attr === 'false' && baseMotion.mq === false,
        `C08_OS_REDUCED_MOTION expected baseline false, got ${JSON.stringify(baseMotion)}`,
      );
      await page.send('Emulation.setEmulatedMedia', {
        features: [{ name: 'prefers-reduced-motion', value: 'reduce' }],
      });
      await page.waitForCondition(
        `window.matchMedia('(prefers-reduced-motion: reduce)').matches === true && document.documentElement.dataset.reducedMotion === 'true'`,
        'C08_OS_REDUCED_MOTION reduce active',
        5_000,
      );
      await page.assertCleanRuntime('C08_OS_REDUCED_MOTION');
      await page.send('Emulation.setEmulatedMedia', {
        features: [{ name: 'prefers-reduced-motion', value: 'no-preference' }],
      });
      await page.waitForCondition(
        `window.matchMedia('(prefers-reduced-motion: reduce)').matches === false && document.documentElement.dataset.reducedMotion === 'false'`,
        'C08_OS_REDUCED_MOTION reset to no-preference',
        5_000,
      );

      await page.captureScreenshot('08_desktop_responsive.png', 1200, 600);
      await page.assertCleanRuntime('C08_RUNTIME');
      console.log('DEV25_CRITERION_08=PASS');
    } finally {
      await page.close();
    }
  }

  // Persist private state for Phase 2 (0600, never logged)
  assert(persistedState, 'C07_STATE Phase 1 must produce persisted state for Phase 2');
  fs.mkdirSync(path.dirname(opts.stateFile), { recursive: true });
  fs.writeFileSync(opts.stateFile, JSON.stringify(persistedState), { mode: 0o600 });

  // =========================================================================
  // CRITERION 09: Consistent UI States (EMPTY, READY, ERROR + correlation_id, UNKNOWN no auto-retry, OFFLINE_LIMITED)
  // =========================================================================
  {
    setStep('C09_EMPTY');
    // Probe B: Actual EMPTY state with zero objects (unauthenticated /app/applicant with no scope hints)
    const emptyPage = await browser.newIsolatedPage(opts.baseUrl, opts.screenshotDir, { width: 390, height: 844 });
    try {
      await emptyPage.navigate('/app/applicant');
      await emptyPage.waitForSelector('[data-testid="home-applicant"]');
      await emptyPage.waitForGone('[data-testid="state-loading"]');
      await emptyPage.waitForSelector('[data-testid="state-empty"]');
      const emptyText = await emptyPage.textOf('[data-testid="state-empty"]');
      assert(emptyText && emptyText.length > 0, 'C09_EMPTY state-empty must render localized non-empty text');
      await emptyPage.assertNoRawI18nKeys('C09_EMPTY');
      assert(!(await emptyPage.exists('[data-testid="state-error"]')), 'C09_EMPTY must not render state-error');
      assert(!(await emptyPage.exists('[data-testid="state-unknown"]')), 'C09_EMPTY must not render state-unknown');
      assert(!(await emptyPage.exists('[data-testid="state-offline"]')), 'C09_EMPTY must not render state-offline');
      assert(
        !(await emptyPage.exists('[data-testid="community-status-card"]')),
        'C09_EMPTY must have zero populated community-status-card',
      );
      await emptyPage.clickWhenEnabled('[data-testid="state-empty"] button');
      await emptyPage.waitForGone('[data-testid="state-loading"]');
      await emptyPage.waitForSelector('[data-testid="state-empty"]');
      await emptyPage.assertCleanRuntime('C09_EMPTY');
    } finally {
      await emptyPage.close();
    }

    setStep('C09_ERR');
    const page = await browser.newIsolatedPage(opts.baseUrl, opts.screenshotDir, { width: 390, height: 844 });
    try {
      await page.loginPersona('member', 'home-member');
      await page.waitForSelector('[data-testid="state-ready"]');

      // Enable expected network errors while injecting controlled 503, transport fail, and offline modes
      page.allowExpectedNetworkErrors = true;
      await page.send('Fetch.enable', {
        patterns: [{ urlPattern: '*/v2/contracts/CR-03.home.read.v1', requestStage: 'Request' }],
      });

      let interceptMode = 'pass';
      let interceptedCount = 0;
      const offFetch = page.on('Fetch.requestPaused', async (ev) => {
        interceptedCount += 1;
        if (interceptMode === 'error503') {
          const errBody = Buffer.from(
            JSON.stringify({
              code: 'TEMPORARILY_UNAVAILABLE',
              correlation_id: 'corr-dev25-sim-503',
              retryable: true,
            }),
          ).toString('base64');
          await page
            .send('Fetch.fulfillRequest', {
              requestId: ev.requestId,
              responseCode: 503,
              responseHeaders: [{ name: 'Content-Type', value: 'application/json' }],
              body: errBody,
            })
            .catch(() => {});
        } else if (interceptMode === 'unknown') {
          await page
            .send('Fetch.failRequest', {
              requestId: ev.requestId,
              errorReason: 'ConnectionReset',
            })
            .catch(() => {});
        } else {
          await page.send('Fetch.continueRequest', { requestId: ev.requestId }).catch(() => {});
        }
      });

      // 9a. ERROR state with correlation_id + retry button
      interceptMode = 'error503';
      await page.clickWhenEnabled('[data-testid="member-refresh-btn"]');
      await page.waitForSelector('[data-testid="state-error"]');
      const corrText = await page.textOf('[data-testid="error-correlation-id"]');
      assert(corrText && corrText.includes('corr-dev25-sim-503'), `C09_ERR missing correlation_id: ${corrText}`);
      await page.waitForSelector('[data-testid="state-retry-btn"]');

      setStep('C09_UNKNOWN');
      // 9b. UNKNOWN state with ZERO auto-retry
      interceptedCount = 0;
      interceptMode = 'unknown';
      await page.clickWhenEnabled('[data-testid="state-retry-btn"]');
      await page.waitForSelector('[data-testid="state-unknown"]');
      const countAtUnknown = interceptedCount;
      await sleep(1100);
      assert(
        interceptedCount === countAtUnknown,
        `C09_UNKNOWN state must NOT auto-retry (before=${countAtUnknown}, after=${interceptedCount})`,
      );

      // Disable Fetch interception before testing OFFLINE_LIMITED
      offFetch();
      await page.send('Fetch.disable');

      setStep('C09_OFFLINE');
      // 9c. OFFLINE_LIMITED with cached read-only snapshot & cleared/disabled actions + PNG 09
      await page.send('Network.emulateNetworkConditions', {
        offline: true,
        latency: 0,
        downloadThroughput: 0,
        uploadThroughput: 0,
      });
      await page.evalJs(`window.dispatchEvent(new Event('offline'))`);
      await page.waitForCondition(`navigator.onLine === false`, 'navigator offline flag', 5_000);
      await page.clickWhenEnabled('[data-testid="member-refresh-btn"]');
      await page.waitForSelector('[data-testid="state-offline"]');
      await page.waitForSelector('[data-testid="offline-cached-at"]');
      await page.waitForSelector('[data-testid="community-status-card"]');
      await page.waitForSelector('[data-testid="permitted-actions-empty"]');
      await page.captureScreenshot('09_ui_states_error_offline.png', 320, 320);

      setStep('C09_RECOVER');
      // 9d. Recover back online -> READY
      await page.send('Network.emulateNetworkConditions', {
        offline: false,
        latency: 0,
        downloadThroughput: -1,
        uploadThroughput: -1,
      });
      await page.evalJs(`window.dispatchEvent(new Event('online'))`);
      await page.waitForCondition(`navigator.onLine === true`, 'navigator online flag', 5_000);
      await page.clickWhenEnabled('[data-testid="state-offline-retry-btn"]');
      await page.waitForSelector('[data-testid="state-ready"]');
      assert(page.pageExceptions.length === 0, `C09_RECOVER uncaught exceptions: ${page.pageExceptions.join('; ')}`);
    } finally {
      await page.close();
    }
    console.log('DEV25_CRITERION_09=PASS');
  }
}

async function runPhase2(browser, opts) {
  setStep('C07_PERSIST');
  assert(fs.existsSync(opts.stateFile), 'C07_PERSIST Phase 2 requires persisted state file from Phase 1');
  const persisted = JSON.parse(fs.readFileSync(opts.stateFile, 'utf8'));
  assert(persisted.sessionCookie && persisted.csrfCookie, 'C07_PERSIST state file missing cookies');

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

    // =========================================================================
    // CRITERION 07 (Part 2): Session + Preferences Survive Real Core Restart + CAS + Reduced Motion
    // =========================================================================
    await page.navigate('/app/settings');
    await page.waitForSelector('[data-testid="settings-view"]');
    await page.waitForCondition(
      `document.documentElement.lang === 'en' && document.querySelector('[data-testid="locale-en-btn"]')?.getAttribute('aria-pressed') === 'true'`,
      'persisted locale=en survived Core restart',
      15_000,
    );
    await page.waitForCondition(
      `(() => { const b = document.querySelector('[data-testid="preferences-save-btn"]'); return Boolean(b && !b.disabled); })()`,
      'settings form unlocked after restart',
    );

    setStep('C07_MOTION');
    // Enable reduced_motion and persist (version 1 -> 2)
    const beforeChecked = await page.evalJs(
      `Boolean(document.querySelector('[data-testid="reduced-motion-toggle"]')?.checked)`,
    );
    if (!beforeChecked) {
      await page.click('[data-testid="reduced-motion-toggle"]');
    }
    await page.click('[data-testid="preferences-save-btn"]');
    await page.waitForCondition(
      `document.documentElement.dataset.reducedMotion === 'true'`,
      'reduced_motion saved & applied to documentElement',
    );
    await page.waitForCondition(
      `(() => { const v = document.querySelector('[data-testid="preferences-version"]')?.textContent || ''; return v.includes('2'); })()`,
      'preferences version incremented to v2',
    );

    setStep('C07_CAS');
    // Verify stale CAS expected_version=1 on TENANT proj-alpha (now v2) returns 409 VERSION_CONFLICT
    const staleCas = await page.browserContractCall('CR-02.preferences.update.v1', {
      request_id: randId('req'),
      scope: { kind: 'TENANT', tenant_id: 'proj-alpha' },
      input: { locale: 'ru', reduced_motion: false },
      idempotency_key: randId('idem-stale'),
      expected_version: 1,
    });
    assert(
      staleCas.status === 409 && staleCas.json?.code === 'VERSION_CONFLICT',
      `C07_CAS stale expected_version=1 expected 409 VERSION_CONFLICT, got ${staleCas.status} ${staleCas.json?.code}`,
    );

    setStep('C07_RELOAD');
    // Reload settings page and verify reduced_motion + en remain intact from DB
    await page.reload();
    await page.waitForSelector('[data-testid="settings-view"]');
    await page.waitForCondition(
      `document.documentElement.lang === 'en' && document.documentElement.dataset.reducedMotion === 'true'`,
      'persisted en + reduced_motion after reload',
    );
    await page.assertNoHorizontalOverflow('C07_SETTINGS');
    await page.assertTouchTargets('C07_SETTINGS');
    await page.captureScreenshot('10_settings_reduced_motion.png', 320, 320);
    console.log('DEV25_CRITERION_07=PASS');

    // =========================================================================
    // CRITERION 10: Honest Future Route, Zero Secret Leaks, All 10 PNGs Verified
    // =========================================================================
    setStep('C10_UNAVAIL');
    await page.navigate('/app/unavailable/project_setup');
    await page.waitForSelector('[data-testid="unavailable-view"]');
    await page.waitForSelector('[data-testid="unavailable-milestone-badge"]');
    await page.click('[data-testid="unavailable-home-btn"]');
    await page.waitForSelector('[data-testid="home-owner"]');
    await page.waitForGone('[data-testid="state-loading"]');

    setStep('C10_HYGIENE');
    // Verify zero secret leakage in DOM text & web storage
    await page.assertNoWebStorageSecrets('C10_STORAGE');
    const domSecretLeak = await page.evalJs(`(() => {
      const text = document.body.innerText || '';
      const pats = [/postgres(ql)?:\\/\\//i, /-----BEGIN/i, /genezis_session=/i, /session_mac/i, /bot_token/i];
      return pats.some((p) => p.test(text));
    })()`);
    assert(!domSecretLeak, 'C10_HYGIENE DOM text must not contain secret material');
    await page.assertCleanRuntime('C10_RUNTIME');

    setStep('C10_PNGS');
    // Verify all 10 screenshots exist on disk with valid PNG magic + IHDR dims
    for (const spec of REQUIRED_SCREENSHOTS) {
      const fullPath = path.join(opts.screenshotDir, spec.name);
      assert(fs.existsSync(fullPath), `C10_PNGS missing screenshot: ${spec.name}`);
      const buf = fs.readFileSync(fullPath);
      verifyPngBuffer(buf, spec.name, spec.minW, spec.minH);
    }
    console.log('DEV25_CRITERION_10=PASS');
  } finally {
    await page.close();
  }
}

async function main() {
  const opts = parseArgs(process.argv.slice(2));
  const chromeBin = resolveChromeBin(opts.chromeBin);
  const adapterToken = readAdapterToken(opts.adapterSecretFile);
  const browser = await CdpBrowser.launch(chromeBin);
  try {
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
  const rawMsg = String(err && err.message ? err.message : err)
    .replace(/postgres(?:ql)?:\/\/\S+/gi, '[REDACTED_DSN]')
    .replace(/genezis_session=[^;\s]+/gi, 'genezis_session=[REDACTED]')
    .replace(/genezis_csrf=[^;\s]+/gi, 'genezis_csrf=[REDACTED]');
  const hasTag = /^(?:ASSERTION_FAILED:\s*)?C\d{2}(?:_[A-Z0-9_]+)?\b/.test(rawMsg);
  const safeMsg = hasTag ? rawMsg : `${currentStepTag} ${rawMsg}`;
  console.error(`DEV25_BROWSER_FAIL: ${safeMsg}`);
  process.exit(1);
});
