#!/usr/bin/env node
// One Chromium process, two isolated real cookie contexts. No npm dependencies.
// This module mocks only the official SDK/provider boundary, never Core HTTP.
import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { createHash, X509Certificate, randomInt, randomUUID } from 'node:crypto';
import { mkdtemp, readFile, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { pathToFileURL } from 'node:url';
import { signProviderAssertion, readPrivateJson, requestJson } from './live_activation_fixture.mjs';

const SDK = 'https://oauth.telegram.org/js/telegram-login.js?6';
const pause = ms => new Promise(resolve => setTimeout(resolve, ms));
const digest = value => createHash('sha256').update(JSON.stringify(value)).digest('hex');
const id = value => { assert.equal(typeof value, 'string', 'missing_returned_id'); assert(value.length > 0 && value.length <= 256, 'invalid_returned_id'); return value; };
const canonical = value => Array.isArray(value) ? value.map(canonical) : value && typeof value === 'object'
  ? Object.fromEntries(Object.keys(value).sort().map(key => [key, canonical(value[key])])) : value;

class Cdp {
  constructor(socket) {
    this.socket = socket; this.seq = 0; this.pending = new Map(); this.listeners = new Set();
    socket.onmessage = ({ data }) => {
      const message = JSON.parse(String(data));
      if (message.id) {
        const pending = this.pending.get(message.id); if (!pending) return;
        this.pending.delete(message.id); clearTimeout(pending.timer);
        if (message.error) pending.reject(new Error('cdp_command_failed')); else pending.resolve(message.result);
      } else for (const listener of this.listeners) listener(message);
    };
    socket.onclose = () => { for (const p of this.pending.values()) { clearTimeout(p.timer); p.reject(new Error('cdp_closed')); } this.pending.clear(); };
  }
  static async connect(url) {
    const socket = new WebSocket(url);
    await new Promise((resolve, reject) => { socket.onopen = resolve; socket.onerror = () => reject(new Error('cdp_unavailable')); });
    return new Cdp(socket);
  }
  call(method, params = {}, sessionId) {
    const messageId = ++this.seq;
    return new Promise((resolve, reject) => {
      const timer = setTimeout(() => { this.pending.delete(messageId); reject(new Error('cdp_timeout')); }, 20_000);
      this.pending.set(messageId, { resolve, reject, timer });
      this.socket.send(JSON.stringify({ id: messageId, method, params, ...(sessionId ? { sessionId } : {}) }));
    });
  }
}

class Page {
  constructor(cdp, sessionId, origin) {
    this.cdp = cdp; this.sessionId = sessionId; this.origin = origin;
    this.records = []; this.inflight = new Map(); this.tasks = new Set(); this.failure = null;
    this.counts = new Map(); this.sdkCalls = 0; this.scriptErrors = 0; this.tenantReads = 0;
    this.listener = message => {
      if (message.sessionId !== this.sessionId) return;
      const task = this.event(message).catch(() => { this.failure = new Error('browser_event_failed'); });
      this.tasks.add(task); void task.finally(() => this.tasks.delete(task));
    };
    cdp.listeners.add(this.listener);
  }
  call(method, params) { return this.cdp.call(method, params, this.sessionId); }
  async evaluate(expression) {
    const value = await this.call('Runtime.evaluate', { expression, returnByValue: true, awaitPromise: true });
    assert(!value.exceptionDetails, 'page_evaluation_failed'); return value.result.value;
  }
  async wait(predicate, label) {
    const deadline = Date.now() + 30_000;
    while (Date.now() < deadline) {
      if (this.failure) throw this.failure;
      const value = await predicate(); if (value) return value;
      await pause(75);
    }
    throw new Error(`browser_wait_${label}`);
  }
  async visible(selector) {
    return this.wait(() => this.evaluate(`(()=>{const e=document.querySelector(${JSON.stringify(selector)});return !!e&&e.getClientRects().length>0})()`), 'visible');
  }
  async fill(selector, value) {
    await this.visible(selector);
    await this.evaluate(`(()=>{const e=document.querySelector(${JSON.stringify(selector)});const p=e instanceof HTMLSelectElement?HTMLSelectElement.prototype:HTMLInputElement.prototype;Object.getOwnPropertyDescriptor(p,'value').set.call(e,${JSON.stringify(value)});e.dispatchEvent(new Event('input',{bubbles:true}));e.dispatchEvent(new Event('change',{bubbles:true}));})()`);
  }
  async click(selector) {
    await this.wait(() => this.evaluate(`(()=>{const e=document.querySelector(${JSON.stringify(selector)});return !!e&&!e.disabled&&e.getClientRects().length>0})()`), 'enabled');
    await this.evaluate(`document.querySelector(${JSON.stringify(selector)}).click()`);
  }
  async result(pathname, action, matches = () => true) {
    const start = this.records.length;
    await action();
    const record = await this.wait(() => this.records.slice(start).find(r => r.path === pathname && matches(r)), 'response');
    assert(record.status >= 200 && record.status < 300, 'core_http_rejected');
    assert(record.body && typeof record.body === 'object' && !Array.isArray(record.body), 'core_response_missing');
    return record;
  }
  async event({ method, params }) {
    if (method === 'Network.requestWillBeSent') {
      const url = new URL(params.request.url);
      if (url.origin !== this.origin || !url.pathname.startsWith('/v2/')) return;
      assert(!url.search, 'credential_query_prohibited');
      assert(/^\/v2\/[A-Za-z0-9._/-]+$/.test(url.pathname), 'unsafe_request_path');
      let request;
      if (params.request.postData) request = JSON.parse(params.request.postData);
      this.inflight.set(params.requestId, { path: url.pathname, method: params.request.method, request });
    } else if (method === 'Network.responseReceived') {
      const request = this.inflight.get(params.requestId); if (request) request.status = params.response.status;
    } else if (method === 'Network.loadingFinished') {
      const request = this.inflight.get(params.requestId); if (!request) return;
      this.inflight.delete(params.requestId);
      const reply = await this.call('Network.getResponseBody', { requestId: params.requestId });
      const bytes = reply.base64Encoded ? Buffer.from(reply.body, 'base64').toString() : reply.body;
      const body = JSON.parse(bytes);
      if (request.path === '/v2/contracts/CR-02.session.read.v1' && request.status === 200
          && body.result?.scope_kind === 'TENANT' && body.result?.purpose === 'STANDARD') this.tenantReads++;
      const key = `${request.method} ${request.path} ${request.status}`;
      this.counts.set(key, (this.counts.get(key) ?? 0) + 1);
      assert(this.records.length < 512, 'bounded_http_journal');
      this.records.push({ ...request, body });
    } else if (method === 'Runtime.exceptionThrown') {
      this.scriptErrors++;
    } else if (method === 'Fetch.requestPaused') {
      const webapp = params.request.url === `${this.origin}/app/vendor/telegram-web-app.js` && this.signedInitData;
      assert(webapp || params.request.url === SDK, 'unexpected_interception');
      const source = webapp
        ? `window.Telegram=window.Telegram||{};window.Telegram.WebApp={initData:${JSON.stringify(this.signedInitData)},initDataUnsafe:{user:{id:999999999}},colorScheme:'light',viewportHeight:900,viewportStableHeight:900,ready(){},expand(){},onEvent(){},offEvent(){}};`
        : `window.Telegram=window.Telegram||{};window.Telegram.Login={auth(options,callback){window.__liveActOidcCallback=callback;window.liveActOidc(JSON.stringify(options));}};`;
      await this.call('Fetch.fulfillRequest', { requestId: params.requestId, responseCode: 200,
        responseHeaders: [{ name: 'Content-Type', value: 'application/javascript' }], body: Buffer.from(source).toString('base64') });
    } else if (method === 'Runtime.bindingCalled' && params.name === 'liveActOidc') {
      this.sdkCalls++;
      const options = JSON.parse(params.payload);
      assert(Number.isSafeInteger(options.client_id) && options.client_id > 0, 'official_numeric_client_id');
      assert.deepEqual(options.scope, ['profile']); assert.match(options.nonce, /^[A-Za-z0-9_-]{43}$/);
      // Supplied by S4's published actual RSA/JWKS fixture, not a verifier stub.
      let token = await this.issueIdToken(options);
      assert.match(token, /^[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+$/);
      await this.evaluate(`window.__liveActOidcCallback({id_token:${JSON.stringify(token)},user:{id:999999999}});delete window.__liveActOidcCallback`);
      token = '';
    }
  }
  async screenshot(directory, name, canaries) {
    assert.match(name, /^[0-9]{2}_[a-z_]+\.png$/);
    const clean = await this.evaluate(`(()=>{const inputs=[...document.querySelectorAll('input[type=password]')];return inputs.every(e=>e.value==='')&&!${JSON.stringify(canaries)}.some(v=>v&&document.body.innerText.includes(v));})()`);
    assert(clean, 'screenshot_secret_guard');
    const png = Buffer.from((await this.call('Page.captureScreenshot', { format: 'png' })).data, 'base64');
    assert(png.length >= 100 && png.length <= 4 * 1024 * 1024, 'screenshot_size');
    assert.equal(png.subarray(0, 8).toString('hex'), '89504e470d0a1a0a');
    await writeFile(path.join(directory, name), png, { mode: 0o600, flag: 'wx' });
  }
  purge() { this.records.length = 0; this.inflight.clear(); }
}

export async function launchJourneyBrowser(chromeBin, origin, certificateSpki) {
  assert.match(origin, /^https?:\/\/127\.0\.0\.1:[0-9]+$/);
  const profile = await mkdtemp(path.join(tmpdir(), 'live-act-browser-'));
  if (certificateSpki !== undefined) assert.match(certificateSpki, /^[A-Za-z0-9+/]{43}=$/);
  const child = spawn(chromeBin, [...(certificateSpki ? [`--ignore-certificate-errors-spki-list=${certificateSpki}`] : []), '--headless=new', '--no-sandbox', '--disable-gpu', '--disable-dev-shm-usage',
    '--no-first-run', '--no-default-browser-check', '--remote-debugging-address=127.0.0.1', '--remote-debugging-port=0',
    `--user-data-dir=${profile}`, 'about:blank'], { stdio: 'ignore' });
  let cdp;
  const contexts = [];
  const close = async () => {
    if (cdp) { for (const browserContextId of contexts) await cdp.call('Target.disposeBrowserContext', { browserContextId }).catch(() => {}); cdp.socket.close(); }
    child.kill('SIGTERM');
    await Promise.race([new Promise(resolve => child.once('exit', resolve)), pause(3000)]);
    if (child.exitCode === null && child.signalCode === null) { child.kill('SIGKILL'); await new Promise(resolve => child.once('exit', resolve)); }
    await rm(profile, { recursive: true, force: true });
  };
  try {
    let port;
    for (let n = 0; n < 200; n++) {
      try { port = (await readFile(path.join(profile, 'DevToolsActivePort'), 'utf8')).split('\n'); break; } catch { await pause(50); }
    }
    assert(port && /^[0-9]+$/.test(port[0]), 'chromium_start_failed');
    cdp = await Cdp.connect(`ws://127.0.0.1:${port[0]}${port[1]}`);
    const page = async () => {
      const { browserContextId } = await cdp.call('Target.createBrowserContext'); contexts.push(browserContextId);
      const { targetId } = await cdp.call('Target.createTarget', { url: 'about:blank', browserContextId });
      const { sessionId } = await cdp.call('Target.attachToTarget', { targetId, flatten: true });
      const result = new Page(cdp, sessionId, origin);
      await result.call('Page.enable'); await result.call('Runtime.enable'); await result.call('Network.enable');
      await result.call('Emulation.setDeviceMetricsOverride', { width: 1200, height: 900, deviceScaleFactor: 1, mobile: false });
      return result;
    };
    return { owner: await page(), reviewer: await page(), close };
  } catch { await close(); throw new Error('browser_start_failed'); }
}

export async function installProviderBoundary(page, issueIdToken) {
  page.issueIdToken = issueIdToken;
  await page.call('Runtime.addBinding', { name: 'liveActOidc' });
  await page.call('Fetch.enable', { patterns: [{ urlPattern: SDK, requestStage: 'Request' }] });
}

const FIRST_OWNER = '/v2/identity/bootstrap/first-owner';
export async function firstOwnerAdmission(owner, reviewer, inputs) {
  const create = await owner.result(FIRST_OWNER, () => owner.click('[data-testid=native-project-create]'));
  const projectId = id(create.body.result.project_id);
  id(create.body.result.community_id); assert.equal(create.body.result.tenant_authority, false);
  const contextRef = id(create.request.pre_session_context_ref);
  const review = '[data-testid=first-owner-reviewer]';
  // label-owned inputs are deliberately indexed within this one scoped form.
  const field = index => `${review} label:nth-of-type(${index}) input`;
  await reviewer.fill(field(1), contextRef); await reviewer.fill(field(2), inputs.reviewerCredential);
  const admission = await reviewer.result(FIRST_OWNER, () => reviewer.click(`${review} button[type=submit]`));
  assert.equal(admission.request.command.op, 'review_first');
  assert.equal(admission.body.result.tenant_authority, false);
  const enrollment = '[data-testid=first-owner-enrollment]';
  await owner.fill(`${enrollment} input`, id(admission.body.result.admission_id));
  const begin = await owner.result(FIRST_OWNER, () => owner.click(`${enrollment} button`));
  assert.equal(begin.request.command.op, 'begin_first');
  await owner.fill(`${enrollment} input[type=password]`, inputs.ownerCredential);
  const complete = await owner.result(FIRST_OWNER, () => owner.click(`${enrollment} button`));
  assert.equal(complete.request.command.challenge_response, begin.body.result.challenge);
  assert.equal(complete.request.command.enrollment_id, begin.body.result.enrollment_id);
  const factorId = id(complete.body.result.factor_id);
  await owner.result(FIRST_OWNER, () => owner.click(`${enrollment} button`), r => r.request.command.op === 'confirm');
  await owner.fill(`${enrollment} input[type=password]`, inputs.ownerCredential);
  const proof = await owner.result(FIRST_OWNER, () => owner.click(`${enrollment} button`));
  assert.equal(proof.request.command.factor_id, factorId);
  const approvalId = id(proof.body.result.approval_id);
  await reviewer.fill(field(2), inputs.reviewerCredential); await reviewer.fill(field(3), projectId);
  await reviewer.fill(field(4), id(begin.body.result.enrollment_id)); await reviewer.fill(field(5), approvalId);
  const approved = await reviewer.result(FIRST_OWNER, () => reviewer.click(`${review} button[type=button]`));
  assert.equal(approved.body.result.state, 'APPROVED'); assert.equal(approved.body.result.approval_id, approvalId);
  const activated = await owner.result(FIRST_OWNER, () => owner.click(`${enrollment} button`));
  assert.equal(activated.body.result.scope_kind, 'TENANT'); assert.equal(activated.body.result.tenant_id, projectId);
  assert.equal(activated.body.result.tenant_authority, true);
  const session = await owner.wait(() => owner.records.findLast(r => r.path === '/v2/contracts/CR-02.session.read.v1'
    && r.body.result?.scope_kind === 'TENANT'), 'tenant_cookie_read');
  assert.equal(session.body.result.tenant_id, projectId); assert.equal(session.body.result.purpose, 'STANDARD');
  return { projectId, factorId, subjectId: id(session.body.result.subject_id), enrollmentId: begin.body.result.enrollment_id, contextRef };
}

export async function confirmedMutation(owner, reviewer, commandId, prepare, inputs, factorId) {
  const assurance = '/v2/contracts/CR-14.assurance.establish.v1';
  const confirm = await owner.result(assurance, prepare, r => r.request.input.op === 'confirm');
  assert.equal(confirm.request.input.command_id, commandId);
  const frozen = digest(canonical(confirm.request.input.request));
  await owner.fill('[data-testid=native-owner-factor]', factorId);
  await owner.fill('[data-testid=native-owner-credential]', inputs.ownerCredential);
  const proof = await owner.result(assurance, () => owner.click('[data-testid=native-register-prove]'));
  assert.equal(digest(canonical(proof.request.input.request)), frozen, 'mutation_changed_before_prove');
  const approvalId = id(proof.body.result.approval_id);
  await reviewer.fill('[data-testid=native-review-id]', approvalId);
  await reviewer.fill('[data-testid=native-review-credential]', inputs.reviewerCredential);
  const approved = await reviewer.result('/v2/contracts/CR-14.assurance.approve.v1', () => reviewer.click('[data-testid=native-review-submit]'));
  assert.equal(approved.body.result.approval_id, approvalId);
  const consumed = await owner.result(`/v2/contracts/${commandId}`, () => owner.click('[data-testid=native-register-consume]'));
  const request = { ...consumed.request }; delete request.security_references;
  assert.equal(digest(canonical(request)), frozen, 'mutation_changed_before_consume');
  return consumed.body.result;
}

export async function independentProviderSource(owner, nominate) {
  const prefix = '/v2/identity/bootstrap/telegram/';
  const begun = await owner.result(`${prefix}begin`, () => owner.click('[data-testid=provider-bootstrap-begin]'));
  const contextRef = id(begun.body.pre_session_context_ref);
  assert.match(begun.body.nonce, /^[A-Za-z0-9_-]{43}$/);
  assert.equal(typeof begun.body.csrf_token, 'string');
  const verified = await owner.result(`${prefix}verify`, () => owner.click('[data-testid=provider-bootstrap-login]'));
  assert.equal(verified.request.pre_session_context_ref, contextRef);
  const candidateReceiptId = id(verified.body.candidate_receipt_id);
  // Nomination is an actual issuer operation. The caller must use S4/S1's
  // published interface/current version, never a made-up candidate or version1.
  const nominationReceiptId = id(await nominate({ owner, candidateReceiptId, contextRef, csrf: begun.body.csrf_token }));
  const status = await owner.result(`${prefix}status`, () => owner.click('[data-testid=provider-bootstrap-status]'));
  assert.equal(status.body.candidate_receipt_id, candidateReceiptId);
  assert.equal(status.body.nomination_receipt_id, nominationReceiptId);
  const bound = await owner.result(`${prefix}bind`, () => owner.click('[data-testid=provider-bootstrap-bind]'));
  assert.equal(bound.body.nomination_receipt_id, nominationReceiptId);
  const finalReceiptId = id(bound.body.provider_assertion_receipt_id);
  const consumed = await owner.result('/v2/contracts/CR-02.bootstrap.session.establish.v1',
    () => owner.click('[data-testid=provider-bootstrap-consume]'));
  assert.equal(consumed.request.input.provider_assertion_receipt_id, finalReceiptId);
  assert.equal(consumed.request.input.nomination_receipt_id, nominationReceiptId);
  assert.equal(consumed.body.result.purpose, 'BOOTSTRAP_RESTRICTED');
  assert.equal(owner.sdkCalls, 1);
  await owner.visible('[data-testid=native-project-name]');
  owner.purge();
  return { contextRef, candidateReceiptId, nominationReceiptId, finalReceiptId };
}

export async function nativeByob(owner, reviewer, inputs, factorId) {
  await owner.fill('[data-testid=native-resource-name]', 'Wave3 connected resource');
  await owner.fill('#native-resource-type', 'GROUP');
  const resource = await confirmedMutation(owner, reviewer, 'CR-01.resource.register.v1',
    () => owner.click('[data-testid=native-register-confirm]'), inputs, factorId);
  const resourceId = id(resource.resource_id);
  assert.equal(resource.role, 'PRIMARY'); assert(Number.isSafeInteger(resource.version) && resource.version > 0);
  await owner.fill('[data-testid=native-custody-token]', inputs.byobToken);
  const custody = await confirmedMutation(owner, reviewer, 'CR-01.custody.intake.v1',
    () => owner.click('[data-testid=native-custody-confirm]'), inputs, factorId);
  const receiptId = id(custody.custody_receipt_id);
  assert.equal(custody.state, 'STORED'); assert.equal(custody.receipt_usable, true);
  assert(Number.isSafeInteger(custody.receipt_version) && custody.receipt_version > 0);
  const staged = await confirmedMutation(owner, reviewer, 'CR-01.binding.stage.v1',
    () => owner.click('[data-testid=native-stage-confirm]'), inputs, factorId);
  const bindingId = id(staged.binding_id);
  assert.equal(staged.resource_id, resourceId); assert.equal(staged.custody_receipt_id, receiptId);
  await owner.fill('[data-testid=native-control-chat]', inputs.chatId);
  const control = await confirmedMutation(owner, reviewer, 'CR-01.resource.control.verify.v1',
    () => owner.click('[data-testid=native-control-confirm]'), inputs, factorId);
  const evidenceId = id(control.evidence_id); assert.equal(control.state, 'VERIFIED');
  const active = await confirmedMutation(owner, reviewer, 'CR-01.binding.activate.v1',
    () => owner.click('[data-testid=native-activate-confirm]'), inputs, factorId);
  assert.equal(active.binding_id, bindingId); assert.equal(active.state, 'ACTIVE');
  await owner.visible('[data-testid=native-byob-active]');
  owner.purge(); reviewer.purge();
  return { resourceId, bindingId, evidenceId };
}

// A real request from the page's actual cookie, for the single acknowledged
// preference mutation and restart readback; no cookie/CSRF value leaves memory.
export async function pageContract(page, commandId, input, scope, expectedVersion) {
  assert.match(commandId, /^CR-[0-9]{2}\.[a-z.]+\.v1$/);
  const result = await page.evaluate(`(async()=>{
    const csrf=document.cookie.split(';').map(v=>v.trim()).find(v=>v.startsWith('genezis_csrf='));
    const request={request_id:crypto.randomUUID(),scope:${JSON.stringify(scope)},input:${JSON.stringify(input)}};
    if(${JSON.stringify(expectedVersion !== undefined)}){request.expected_version=${JSON.stringify(expectedVersion ?? null)};request.idempotency_key=crypto.randomUUID();}
    const response=await fetch(${JSON.stringify(`/v2/contracts/${commandId}`)},{method:'POST',credentials:'same-origin',cache:'no-store',
      headers:{'Content-Type':'application/json','X-Contract-Manifest':'2','X-Contract-Version':'1',...(csrf?{'X-CSRF-Token':decodeURIComponent(csrf.slice(13))}:{})},body:JSON.stringify(request)});
    if(!response.ok)return {ok:false};const body=await response.json();return {ok:true,result:body.result};
  })()`);
  assert(result?.ok && result.result, 'real_cookie_contract_failed'); return result.result;
}

export async function persistPreferenceAcrossRestart(owner, restartCore) {
  const scope = { kind: 'GLOBAL_OWNER' };
  const before = await pageContract(owner, 'CR-02.preferences.read.v1', {}, scope);
  assert(Number.isSafeInteger(before.version) && before.version > 0);
  const desired = { locale: before.locale === 'en' ? 'ru' : 'en', reduced_motion: !before.reduced_motion };
  const saved = await pageContract(owner, 'CR-02.preferences.update.v1', desired, scope, before.version);
  assert.equal(saved.locale, desired.locale); assert.equal(saved.reduced_motion, desired.reduced_motion);
  assert(Number.isSafeInteger(saved.version) && saved.version > before.version);
  const exchangeCount = page => page.records.filter(r => r.path === '/v2/auth/telegram/webapp'
    || r.path === '/v2/identity/bootstrap/telegram/verify' || r.path === '/v2/contracts/CR-02.bootstrap.session.establish.v1').length;
  const beforeReload = exchangeCount(owner); const sdkBefore = owner.sdkCalls;
  await restartCore();
  const current = await owner.result('/v2/contracts/CR-02.session.read.v1', () => owner.call('Page.reload', { ignoreCache: true }));
  assert.equal(current.body.result.scope_kind, 'TENANT'); assert.equal(current.body.result.purpose, 'STANDARD');
  const hydrated = await pageContract(owner, 'CR-02.preferences.read.v1', {}, scope);
  assert.equal(hydrated.locale, desired.locale); assert.equal(hydrated.reduced_motion, desired.reduced_motion);
  assert.equal(hydrated.version, saved.version);
  assert.equal(exchangeCount(owner), beforeReload, 'valid_session_exchanged_again'); assert.equal(owner.sdkCalls, sdkBefore);
  return { acknowledged: true, persisted: true, noRepeatedExchange: true };
}

export async function installSignedWebAppBoundary(page, initData) {
  assert.equal(typeof initData, 'string'); assert(initData.length > 32 && initData.length <= 16384);
  page.signedInitData = initData;
  // Explicit external WebApp SDK boundary, containing genuine HMAC-signed input.
  // Core /v2/auth/telegram/webapp and every cookie read remain unintercepted.
  await page.call('Fetch.enable', { patterns: [{ urlPattern: `${page.origin}/app/vendor/telegram-web-app.js`, requestStage: 'Request' }] });
}

// Composition is local to this owned browser module, not a guessed S4 API.
// The two callbacks must be wired to published real nomination/restart operations
// by the Rust/fixture entrypoint. No dynamic success is claimed before that wiring.
export async function runConnectedBrowser({ origin, chromeBin, screenshotDir, sourceCommit, sourceTree,
  reviewerInitData, reviewerSubjectId, oidcConfig, ownerCredential, reviewerCredential, byobToken, chatId, certificateSpki,
  nominate, membershipScope, restartCore, botApiUrl, caPath }) {
  assert.match(sourceCommit, /^[a-f0-9]{40}$/); assert.match(sourceTree, /^[a-f0-9]{40}$/);
  assert.equal(typeof nominate, 'function'); assert.equal(typeof membershipScope, 'function'); assert.equal(typeof restartCore, 'function');
  assert.match(chatId, /^-[1-9][0-9]*$/);
  const inputs = { ownerCredential, reviewerCredential, byobToken, chatId };
  const canaries = [ownerCredential, reviewerCredential, byobToken, reviewerInitData];
  const browser = await launchJourneyBrowser(chromeBin, origin, certificateSpki);
  const { owner, reviewer } = browser;
  const screenshotNames = [];
  const screenshot = async (page, name) => { await page.screenshot(screenshotDir, name, canaries); screenshotNames.push(name); };
  let evidence;
  try {
    await installSignedWebAppBoundary(reviewer, reviewerInitData);
    const login = await reviewer.result('/v2/auth/telegram/webapp', () => reviewer.call('Page.navigate', { url: `${origin}/app/entry` }));
    assert.equal(login.body.authenticated, true); assert.equal(login.body.owner_bootstrap_required, false);
    assert.equal(login.body.subject_id, id(reviewerSubjectId)); assert.equal(login.body.role, 'member');
    await reviewer.visible('[data-testid=first-owner-reviewer]');
    assert.equal(await reviewer.evaluate('!!document.querySelector("[data-testid=persona-select]")'), false);
    await screenshot(reviewer, '01_reviewer_session.png');
    await installProviderBoundary(owner, options => {
      assert.equal(String(options.client_id), String(oidcConfig.oidc.client_id));
      return signProviderAssertion(oidcConfig, options.nonce);
    });
    await owner.call('Page.navigate', { url: `${origin}/app/entry` });
    await independentProviderSource(owner, nominate);
    await screenshot(owner, '02_restricted_session.png');
    await owner.fill('[data-testid=native-project-name]', 'Wave3 connected project');
    const admitted = await firstOwnerAdmission(owner, reviewer, inputs);
    await screenshot(owner, '03_committed_tenant.png');
    const byob = await nativeByob(owner, reviewer, inputs, admitted.factorId);
    await screenshot(owner, '04_active_byob.png');
    const scope = await membershipScope({ projectId: admitted.projectId, resourceId: byob.resourceId, bindingId: byob.bindingId, subjectId: admitted.subjectId });
    const policy = await policyMembershipJourney(owner, { ...admitted, ...byob }, scope, { botApiUrl, caPath, oidcConfig });
    const persisted = await persistPreferenceAcrossRestart(owner, restartCore);
    assert(persisted.acknowledged && persisted.persisted && persisted.noRepeatedExchange);
    await screenshot(owner, '05_persisted_reload.png');
    assert.equal(await owner.evaluate('!!document.querySelector("[data-testid=persona-select]")'), false);
    assert.equal(owner.scriptErrors + reviewer.scriptErrors, 0, 'browser_script_exception');
    const counts = new Map();
    for (const page of [owner, reviewer]) for (const [key, count] of page.counts) counts.set(key, (counts.get(key) ?? 0) + count);
    const requests = [...counts].map(([key, count]) => {
      const [method, requestPath, status] = key.split(' ');
      assert(!requestPath.includes('testing') && !requestPath.includes('synthetic'), 'pilot_testing_request');
      return { method, path: requestPath, status: Number(status), count };
    });
    const countPath = pathname => requests.filter(r => r.path === pathname && r.status >= 200 && r.status < 300).reduce((n, r) => n + r.count, 0);
    assert.equal(countPath('/v2/identity/bootstrap/telegram/verify'), 1);
    assert.equal(countPath('/v2/contracts/CR-02.bootstrap.session.establish.v1'), 1);
    assert.equal(countPath('/v2/contracts/CR-02.preferences.update.v1'), 1);
    assert(owner.tenantReads >= 2, 'two_actual_tenant_hydrations_required');
    evidence = { policy, project_id: admitted.projectId, resource_id: byob.resourceId, binding_id: byob.bindingId, source_commit: sourceCommit, source_tree: sourceTree, separate_cookie_contexts: 2,
      sdk_boundary_calls: owner.sdkCalls, verified_provider_consumes: countPath('/v2/contracts/CR-02.bootstrap.session.establish.v1'),
      tenant_session_reads: owner.tenantReads, acknowledged_mutations: 1,
      persisted_after_restart: true, no_repeated_exchange: true, frozen_mutations: 5,
      screenshot_names: screenshotNames, safe_requests: requests };
  } finally {
    owner.purge(); reviewer.purge(); owner.issueIdToken = null; reviewer.signedInitData = '';
    inputs.ownerCredential = ''; inputs.reviewerCredential = ''; inputs.byobToken = '';
    canaries.fill(''); await browser.close();
  }
  return evidence;
}

export async function issueCurrentNomination(owner, candidateReceiptId, csrf, currentAdmissionVersion) {
  id(candidateReceiptId);
  assert(Number.isSafeInteger(currentAdmissionVersion) && currentAdmissionVersion > 0);
  assert.equal(typeof csrf, 'string');
  const response = await owner.result('/v2/identity/bootstrap/telegram/nomination', () => owner.evaluate(`(async()=>{
    const response=await fetch('/v2/identity/bootstrap/telegram/nomination',{method:'POST',credentials:'same-origin',cache:'no-store',
      headers:{'Content-Type':'application/json','X-CSRF-Token':${JSON.stringify(csrf)}},
      body:JSON.stringify({candidate_receipt_id:${JSON.stringify(candidateReceiptId)},expected_admission_version:${currentAdmissionVersion}})});
    return response.status;
  })()`));
  return id(response.body.nomination_receipt_id);
}

// Private stdin/stdout are an IPC transport, never functional stdout/artifacts.
// Exactly one initial config, three bounded requests/replies, then safe evidence.
class PrivateLines {
  constructor() {
    this.buffer = ''; this.lines = []; this.waiter = null; this.failed = false; this.received = 0;
    this.onData = chunk => {
      if (this.failed) return;
      this.buffer += chunk.toString('utf8');
      if (Buffer.byteLength(this.buffer) > 262144) { this.fail(); return; }
      let split;
      while ((split = this.buffer.indexOf('\n')) >= 0) {
        const line = this.buffer.slice(0, split); this.buffer = this.buffer.slice(split + 1);
        if (++this.received > 4 || !line || Buffer.byteLength(line) > 262144) { this.fail(); return; }
        if (this.waiter) { const waiter = this.waiter; this.waiter = null; waiter.resolve(line); }
        else if (this.lines.length < 1) this.lines.push(line); else { this.fail(); return; }
      }
    };
    this.onEnd = () => this.fail();
    process.stdin.on('data', this.onData); process.stdin.on('end', this.onEnd); process.stdin.on('error', this.onEnd);
  }
  fail() { this.failed = true; if (this.waiter) { const waiter = this.waiter; this.waiter = null; waiter.reject(new Error('private_ipc_closed')); } }
  async read() {
    if (this.failed) throw new Error('private_ipc_failed');
    let line;
    if (this.lines.length) line = this.lines.shift();
    else line = await new Promise((resolve, reject) => {
      const timer = setTimeout(() => { this.waiter = null; reject(new Error('private_ipc_timeout')); }, 150000);
      this.waiter = { resolve: value => { clearTimeout(timer); resolve(value); }, reject: error => { clearTimeout(timer); reject(error); } };
    });
    const value = JSON.parse(line); assert(value && typeof value === 'object' && !Array.isArray(value)); return value;
  }
  async send(value) {
    const line = JSON.stringify(value) + '\n'; assert(Buffer.byteLength(line) <= 65536);
    await new Promise((resolve, reject) => process.stdout.write(line, error => error ? reject(new Error('private_ipc_write_failed')) : resolve()));
  }
  close() { process.stdin.off('data', this.onData); process.stdin.off('end', this.onEnd); process.stdin.off('error', this.onEnd); process.stdin.pause(); this.buffer = ''; this.lines.length = 0; }
}
function closedKeys(value, expected) { assert.deepEqual(Object.keys(value).sort(), [...expected].sort(), 'private_ipc_closed_shape'); }

async function main() {
  const channel = new PrivateLines();
  let config;
  try {
    const initial = await channel.read(); closedKeys(initial, ['type', 'config']); assert.equal(initial.type, 'init');
    config = initial.config;
    closedKeys(config, ['origin', 'chromeBin', 'screenshotDir', 'sourceCommit', 'sourceTree', 'reviewerInitData',
      'mockConfigPath', 'caPath', 'botApiUrl', 'ownerCredential', 'reviewerCredential', 'reviewerSubjectId', 'byobToken', 'chatId']);
    const oidcConfig = readPrivateJson(config.mockConfigPath);
    // Trust only this disposable fixture leaf's verified key in this process.
    // Core independently validates actual JWKS TLS against its mounted CA.
    const certificate = new X509Certificate(await readFile(oidcConfig.tls.cert));
    const ca = new X509Certificate(await readFile(config.caPath));
    assert(certificate.checkIssued(ca) && certificate.verify(ca.publicKey), 'fixture_certificate_chain');
    assert.equal(certificate.checkIP('127.0.0.1'), '127.0.0.1');
    const certificateSpki = createHash('sha256').update(certificate.publicKey.export({ type: 'spki', format: 'der' })).digest('base64');
    let sequence = 0;
    const evidence = await runConnectedBrowser({ ...config, oidcConfig, certificateSpki,
      nominate: async ({ owner, candidateReceiptId, csrf }) => {
        assert.equal(++sequence, 1);
        await channel.send({ type: 'admission_version', id: sequence, candidate_receipt_id: id(candidateReceiptId) });
        const reply = await channel.read(); closedKeys(reply, ['type', 'id', 'admission_version']);
        assert.equal(reply.type, 'reply'); assert.equal(reply.id, sequence);
        return issueCurrentNomination(owner, candidateReceiptId, csrf, reply.admission_version);
      },
      membershipScope: async ({ projectId, resourceId, bindingId, subjectId }) => {
        assert.equal(++sequence, 2);
        await channel.send({ type: 'membership_scope', id: sequence, project_id: id(projectId), resource_id: id(resourceId), binding_id: id(bindingId), subject_id: id(subjectId) });
        const reply = await channel.read(); closedKeys(reply, ['type', 'id', 'scope']);
        assert.equal(reply.type, 'reply'); assert.equal(reply.id, sequence); return reply.scope;
      },
      restartCore: async () => {
        assert.equal(++sequence, 3);
        await channel.send({ type: 'restart', id: sequence });
        const reply = await channel.read(); closedKeys(reply, ['type', 'id', 'restarted']);
        assert.equal(reply.type, 'reply'); assert.equal(reply.id, sequence); assert.equal(reply.restarted, true);
      },
    });
    assert.equal(sequence, 3);
    await channel.send({ type: 'evidence', id: 4, evidence });
  } catch {
    // No caught exception, provider payload or credential reaches the parent.
    await channel.send({ type: 'failed' }).catch(() => {}); process.exitCode = 1;
  } finally {
    if (config) { config.reviewerInitData = ''; config.ownerCredential = ''; config.reviewerCredential = ''; config.byobToken = ''; }
    channel.close();
  }
}
if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) await main();

// Only the existing Chromium Tenant cookie authenticates Core; it never crosses
// stdout IPC. External membership is a declared mock observation, not an outcome.
export async function policyMembershipJourney(owner, ids, scope, { botApiUrl, caPath, oidcConfig }) {
  closedKeys(scope, ['grant_id', 'binding_epoch', 'credential_epoch', 'custody_receipt_id', 'binding_version', 'resource_version', 'bot_id', 'now_seconds']);
  for (const field of ['binding_epoch', 'credential_epoch', 'binding_version', 'resource_version', 'now_seconds']) {
    assert(Number.isSafeInteger(scope[field]) && scope[field] > 0, 'actual_membership_scope_counter');
  }
  const binding = await pageContract(owner, 'CR-01.binding.read.v1', { binding_id: ids.bindingId }, { kind: 'TENANT', tenant_id: ids.projectId });
  for (const [field, expected] of [['binding_id', ids.bindingId], ['primary_resource_id', ids.resourceId],
    ['custody_receipt_id', scope.custody_receipt_id], ['binding_epoch', scope.binding_epoch],
    ['credential_epoch', scope.credential_epoch], ['version', scope.binding_version], ['bot_id', scope.bot_id]]) assert.equal(binding[field], expected);
  assert.equal(binding.binding_state, 'ACTIVE');
  const byob = oidcConfig.bots.find(bot => String(bot.id) === scope.bot_id);
  assert(byob && byob !== oidcConfig.bots[0], 'actual_byob_scope_required');
  assert.match(botApiUrl, /^http:\/\/127\.0\.0\.1:[0-9]+$/);
  const mock = async (endpoint, body) => {
    const reply = await requestJson({ url: `${botApiUrl}${endpoint}`, ...(body === undefined ? {} : { method: 'POST', headers: { 'content-type': 'application/json' }, body }) });
    assert.equal(reply.status, 200, 'membership_mock_request_failed'); return reply.body;
  };
  const cookies = await owner.call('Network.getCookies', { urls: [owner.origin] });
  let cookie = cookies.cookies.find(value => value.name === 'genezis_session')?.value;
  assert.equal(typeof cookie, 'string'); assert(cookie.length > 32, 'actual_tenant_cookie_missing');
  const selectors = { binding_id: ids.bindingId, custody_receipt_id: id(scope.custody_receipt_id),
    binding_epoch: scope.binding_epoch, credential_epoch: scope.credential_epoch,
    resource_id: ids.resourceId, grant_id: id(scope.grant_id) };
  const worker = async bodyText => {
    const reply = await requestJson({ url: `${owner.origin}/internal/worker/admit`, method: 'POST', ca_file: caPath,
      headers: { 'content-type': 'application/json', origin: owner.origin, 'x-worker-session-cookie': cookie }, body_text: bodyText });
    assert.equal(reply.status, 200, 'actual_policy_worker_rejected'); return reply.body;
  };
  try {
    const rule = { ruleId: `liveact-membership-${randomUUID()}`, tenantId: ids.projectId, resourceId: ids.resourceId,
      version: 1, enabled: true, trigger: 'MODERATION_FACT', limitsVersion: 2,
      predicate: { op: 'all', args: [{ op: 'eq', field: 'fact.kind', value: 'TELEGRAM_MEMBERSHIP_PRESENT' }, { op: 'eq', field: 'fact.count', value: 1 }] },
      actions: [{ type: 'restrict', durationSeconds: 30, dimension: 'sendMessages' }] };
    const configured = await worker(JSON.stringify({ op: 'configure_membership_rule', ...selectors, rule_json: JSON.stringify(rule) }));
    assert.equal(configured.status, 'RULE_SAVED'); assert.equal(configured.rule_id, rule.ruleId);
    // Preserve the actual unbounded canonical JSON number without Number/float.
    assert.match(configured.rule_version, /^[1-9][0-9]*e[0-9]+$/);
    const pollBase = JSON.stringify({ op: 'poll_membership_event', ...selectors, rule_id: id(configured.rule_id) });
    const poll = pollBase.slice(0, -1) + ',"rule_version":' + configured.rule_version + '}';
    const membership = { update_id: randomInt(1, 2147483647), date: scope.now_seconds,
      user_id: randomInt(1000000000, 2000000000), status: 'member' };
    assert(!oidcConfig.bots.some(bot => Number(bot.id) === membership.user_id));
    assert.notEqual(membership.user_id, Number(oidcConfig.oidc.user_id));
    assert.notEqual(membership.user_id, Number(oidcConfig.reviewer_user_id));
    await mock('/__fixture/membership', { bot_id: Number(scope.bot_id), membership });
    const before = await mock('/__fixture/counts');
    const outcome = await worker(poll);
    assert.equal(outcome.status, 'POLICY_EVALUATED'); assert.equal(outcome.disposition, 'MATCH');
    assert.equal(outcome.provider_update_id, membership.update_id); assert.equal(outcome.consumer_applied_count, 2);
    assert.equal(outcome.rule_id, configured.rule_id); assert.equal(outcome.rule_version, configured.rule_version);
    assert.equal(outcome.effect_status, 'CONFIRMED'); assert.equal(outcome.adapter_calls, 1);
    assert.equal(outcome.unknown_effect_id, null);
    assert.equal(outcome.operation_ids.length, 1); assert.equal(outcome.operation_ids[0], outcome.operation_id);
    const after = await mock('/__fixture/counts');
    assert.equal(after.restrictChatMember, (before.restrictChatMember ?? 0) + 1);
    const replay = await worker(poll);
    assert.equal(replay.status, 'EVALUATION_REPLAY'); assert.equal(replay.consumer_applied_count, 0); assert.equal(replay.adapter_calls, 0);
    for (const field of ['inbox_event_id', 'input_id', 'rule_id', 'rule_version', 'evaluation_id', 'causal_commit_id', 'plan_id', 'root_id']) assert.equal(replay[field], outcome[field]);
    assert.deepEqual(replay.operation_ids, outcome.operation_ids);
    const terminal = await mock('/__fixture/counts'); assert.equal(terminal.restrictChatMember, after.restrictChatMember);
    return { provider_update_id: outcome.provider_update_id, event_id: id(outcome.inbox_event_id), input_id: id(outcome.input_id),
      rule_id: id(outcome.rule_id), rule_version: outcome.rule_version, evaluation_id: id(outcome.evaluation_id),
      causal_commit_id: id(outcome.causal_commit_id), plan_id: id(outcome.plan_id), root_id: id(outcome.root_id),
      operation_id: id(outcome.operation_id), effect_id: id(outcome.effect_id), adapter_calls: outcome.adapter_calls, terminal_replay_no_send: true };
  } finally { cookie = ''; for (const value of cookies.cookies) value.value = ''; }
}
